//! The machines and services of a person that agents may need, in one private file on the
//! computer. No repository can say these things, and none may ever hold them. So nothing here goes
//! into the log, and `leaks` keeps the addresses out of notes that are shared.
use crate::{Result, branch, computer, connect::home, interview::today, snapshot};
use jiff::civil::Date;
use regex::Regex;
use serde_json::{Map, Value};
use std::{
    collections::BTreeSet,
    fmt::Write as _,
    fs,
    io::{ErrorKind, Write as _},
    net::IpAddr,
    path::PathBuf,
    sync::LazyLock,
    time::Duration,
};

const TEMPLATE: &str = include_str!("templates/environment.txt");
/// The fields of an entry that are shown, in this order.
const FIELDS: [&str; 10] = [
    "what", "care", "where", "address", "reach", "needs", "key_in", "runs", "note", "checked",
];
const INSIDE: &str = "inside";
/// How deep places can be inside each other.
const DEEP: usize = 8;

struct Place {
    name: String,
    /// The places around it, the outermost first.
    around: Vec<String>,
    /// Its fields with their text. One that looks like a secret has none.
    fields: Vec<(&'static str, Option<String>)>,
}

impl Place {
    fn get(&self, field: &str) -> Option<&str> {
        let found = self.fields.iter().find(|(name, _)| *name == field)?;
        found.1.as_deref()
    }

    /// The names that lead to it, such as `homelab/media-vm`.
    fn path(&self) -> String {
        let all = self.around.iter().chain([&self.name]);
        all.map(String::as_str).collect::<Vec<_>>().join("/")
    }

    fn age(&self, today: Date) -> String {
        let Some(day) = self.get("checked") else {
            return "never checked".into();
        };
        let Ok(day) = day.parse::<Date>() else {
            return "checked on an unreadable day".into();
        };
        match (today - day).get_days() {
            0 => "checked today".into(),
            1 => "checked yesterday".into(),
            days if days > 1 => format!("checked {days} days ago"),
            _ => "checked on a day that is still to come".into(),
        }
    }

    fn line(&self, today: Date) -> String {
        let what = self.get("what").unwrap_or("nobody wrote down what it is");
        let one = |text: &str| text.replace('\n', " ").trim_end_matches('.').to_owned();
        let care = self.get("care").map(|c| format!(" CARE: {}.", one(c)));
        let care = care.unwrap_or_default();
        format!("{}: {}.{care} ({})", self.name, one(what), self.age(today))
    }
}

#[derive(Default)]
struct List {
    places: Vec<Place>,
    /// What is wrong with the file. Never what it says there, which could be a secret.
    faults: Vec<String>,
    /// What no shared text may hold.
    ips: BTreeSet<IpAddr>,
    hosts: BTreeSet<String>,
}

fn path() -> Result<PathBuf> {
    Ok(home()?.join("environment.yaml"))
}

/// Whether a value holds a password in one of the forms that are common in commands and settings.
fn password(text: &str) -> bool {
    const FORMS: [&str; 7] = [
        r"://[^/\s:@]*:[^/\s@]+@",
        r"\bsshpass\s+-p",
        // `-P3306` is a port.
        r"\bmysql\S*\s(.*\s)?(?-i:-p)\S",
        // `-u 1000:1000` is a user and a group.
        r"\s(-u|--user)[ =]?([^\s:=]*[^\s:=\d][^\s:]*:\S|\d+:\d*[^\s\d])",
        r"\bbearer\s+\S{8}",
        r"--?(password|passwd|passphrase|token|secret)[= ]\S",
        // `1Password: entry` is a place that keeps one.
        r"(^|\W)(([a-z_]\w*)?(password|passwd|passphrase|token|secret|api_?key)|pw|pass)\s*[=:]\s*\S",
    ];
    // It is asked for every value and every name.
    static ALL: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(&format!("(?i){}", FORMS.join("|"))).ok());
    // Without the forms, nobody can say that there is none.
    branch::secret(text).is_some() || ALL.as_ref().is_none_or(|all| all.is_match(text))
}

/// A name for a text: of one line, not too long, and without a key that stands in its place.
fn named_as(name: &str) -> String {
    const LONG: usize = 60;
    if password(name) {
        return "(a name that looks like a key)".into();
    }
    let short: String = name.chars().take(LONG).collect();
    short.replace(char::is_control, " ")
}

/// The IP addresses in a text, however they are written there, without those that every computer
/// has. A version of four numbers looks the same.
fn ips(text: &str) -> BTreeSet<IpAddr> {
    const FORMS: &str = r"[0-9]+(?:\.[0-9]+)+|[0-9a-fA-F]*:[0-9a-fA-F:.]+";
    static ALL: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(FORMS).ok());
    let Some(forms) = ALL.as_ref() else {
        return BTreeSet::new();
    };
    let mut all = BTreeSet::new();
    for found in forms.find_iter(text) {
        let whole = found.as_str().trim_end_matches('.');
        // `8080:10.0.0.5:80` is an address between two ports.
        match whole
            .parse()
            .or_else(|_| whole.trim_end_matches(':').parse())
        {
            Ok(ip) => drop(all.insert(ip)),
            Err(_) => all.extend(whole.split(':').filter_map(|p| p.parse::<IpAddr>().ok())),
        }
        // In `node:fd00::1` the end of the word before it looks like a part of the address.
        let ends = whole.match_indices(':').map(|(at, _)| &whole[at + 1..]);
        all.extend(ends.filter_map(|end| end.parse::<IpAddr>().ok()));
    }
    // `::ffff:10.0.0.5` is 10.0.0.5.
    let mut all: BTreeSet<_> = all.iter().map(IpAddr::to_canonical).collect();
    all.retain(|ip| !ip.is_loopback() && !ip.is_unspecified());
    all
}

/// Whether an address means something only in somebody's own network.
fn own(ip: &IpAddr) -> bool {
    match ip {
        // The last are those of Tailscale and other providers that share addresses.
        IpAddr::V4(ip) => {
            ip.is_private() || (ip.octets()[0] == 100 && ip.octets()[1] & 0xc0 == 0x40)
        }
        IpAddr::V6(ip) => ip.is_unique_local(),
    }
}

/// The host names in the text of an `address`, which may be a URL or have a port. A name without
/// a dot can be any word, so it is none.
fn hosts(text: &str) -> impl Iterator<Item = String> {
    let ends = |c: char| c.is_whitespace() || ",;|\"'`()[]{}<>".contains(c);
    let words = text.split(ends);
    words.filter_map(|word| {
        let word = word.split_once("://").map_or(word, |w| w.1);
        let word = word.split(['/', '?', '#']).next()?;
        let word = word.rsplit('@').next()?.split(':').next()?;
        let host = word
            .trim_start_matches("*.")
            .trim_matches('.')
            .to_lowercase();
        let (_, last) = host.rsplit_once('.')?;
        // Neither a version, nor an IP address, nor "i.e.".
        (last.len() > 1 && last.starts_with(char::is_alphabetic)).then_some(host)
    })
}

/// Every text in a value, also in one of a form that is not shown.
fn all_texts(value: &Value) -> Vec<&str> {
    match value {
        Value::String(text) => vec![text],
        Value::Array(all) => all.iter().flat_map(all_texts).collect(),
        Value::Object(all) => {
            let inner = |(key, value)| [vec![String::as_str(key)], all_texts(value)].concat();
            all.iter().flat_map(inner).collect()
        }
        _ => Vec::new(),
    }
}

/// A value as one text. Lists are joined.
fn text(value: &Value) -> Option<String> {
    let one = |v: &Value| match v {
        Value::String(s) => Some(s.trim().to_owned()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    };
    let text = match value {
        Value::Array(all) => all.iter().map(one).collect::<Option<Vec<_>>>()?.join(", "),
        value => one(value)?,
    };
    Some(text.replace(|c: char| c.is_control() && c != '\n', " "))
}

impl List {
    fn parse(raw: &str) -> Result<Self> {
        // The parser's own message shows lines of the file.
        let all: Value = serde_saphyr::from_str(raw).map_err(|e| {
            let line = e.location().map(|l| format!(" near line {}", l.line()));
            format!("it is no valid YAML{}", line.unwrap_or_default())
        })?;
        // Anywhere, also in a field that is left out and in a comment.
        let mut list = Self {
            ips: ips(raw).into_iter().filter(own).collect(),
            ..Self::default()
        };
        match &all {
            Value::Null => {}
            Value::Object(all) => {
                for (key, value) in all {
                    match key.as_str() {
                        "places" => list.add(value, &[]),
                        _ => list.faults.push(
                            "something stands beside places: and is left out. Every entry belongs below it".into(),
                        ),
                    }
                }
            }
            _ => return Err("it has to begin with places:".into()),
        }
        Ok(list)
    }

    fn add(&mut self, places: &Value, around: &[String]) {
        let inside = around.join("/");
        let places = match places {
            Value::Null => return,
            Value::Object(places) => places,
            _ => {
                self.faults.push(match around {
                    [] => "places: has to hold names, each with its fields below it".into(),
                    _ => format!("{INSIDE}: of {inside} has to hold names, each with its fields"),
                });
                return;
            }
        };
        if around.len() >= DEEP {
            let fault = format!("what is inside {inside} is left out, it is too deep");
            return self.faults.push(fault);
        }
        for (name, fields) in places {
            self.one(name, fields, around);
        }
    }

    fn one(&mut self, name: &str, fields: &Value, around: &[String]) {
        let mut place = Place {
            name: named_as(name),
            around: around.to_vec(),
            fields: Vec::new(),
        };
        let path = place.path();
        let empty = Map::new();
        let fields = match fields {
            Value::Object(fields) => fields,
            Value::Null => &empty,
            _ => {
                let fault = format!("{path} has to hold fields, such as what:");
                return self.faults.push(fault);
            }
        };
        for field in FIELDS {
            let Some(value) = fields.get(field).filter(|v| !v.is_null()) else {
                continue;
            };
            for text in all_texts(value) {
                if matches!(field, "address" | "reach") {
                    self.ips.extend(ips(text));
                }
                if field == "address" {
                    self.hosts.extend(hosts(text));
                }
            }
            let Some(text) = text(value) else {
                self.faults.push(format!(
                    "{field}: of {path} is left out, it has to be a text or a list of texts"
                ));
                continue;
            };
            let bad = password(&text);
            if bad {
                self.faults.push(format!(
                    "{field}: of {path} looks as if it holds a password or key, so it is left out. Take it out of the file, and say in key_in: where it is kept"
                ));
            }
            place.fields.push((field, (!bad).then_some(text)));
        }
        let known = |k: &str| k == INSIDE || FIELDS.contains(&k);
        for key in fields.keys().filter(|k| !known(k)) {
            let key = named_as(key);
            self.faults.push(format!(
                "{key}: of {path} is no known field, so it is left out. The fields are {} and {INSIDE}",
                FIELDS.join(", ")
            ));
        }
        self.places.push(place);
        if let Some(more) = fields.get(INSIDE) {
            self.add(more, &[around, &[named_as(name)]].concat());
        }
    }

    /// The places that a name means. `homelab/media-vm` tells two of the same name apart.
    fn find(&self, name: &str) -> Vec<&Place> {
        let name = format!("/{}", name.trim_matches('/').to_lowercase());
        let same = |p: &&Place| format!("/{}", p.path().to_lowercase()).ends_with(&name);
        self.places.iter().filter(same).collect()
    }
}

/// `None` if there is no file.
fn read() -> Result<Option<List>> {
    let path = path()?;
    let wrong = |why: String| format!("cannot read {}: {why}", path.display());
    match fs::read_to_string(&path) {
        Ok(raw) => Ok(Some(List::parse(&raw).map_err(|e| wrong(e.to_string()))?)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(wrong(e.to_string()).into()),
    }
}

/// What makes the file less private than it should be.
fn exposed() -> Result<Vec<String>> {
    let path = path()?;
    let mut all = Vec::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if fs::metadata(&path)?.permissions().mode() & 0o077 != 0 {
            all.push("other users of this computer can read it. chmod 600 changes that".into());
        }
    }
    let folder = path.parent().ok_or("expected a folder")?;
    if let Ok(root) = snapshot::root(folder) {
        all.push(format!(
            "it is inside the Git repository {}. Make sure that it is never committed",
            root.display()
        ));
    }
    Ok(all)
}

/// The answer to `undercar environment`, with a name for one place.
pub fn look(name: Option<&str>) -> Result<String> {
    let path = path()?;
    let Some(list) = read()? else {
        return Ok(format!(
            "There is no list of machines and services on this computer.\nIt would be {}, and undercar environment --new makes it from a template with instructions.\nIn a cloud container it is always missing, because it never leaves the person's own computer. Ask the person for what you need.\n",
            path.display()
        ));
    };
    let today = today();
    let mut out = String::new();
    match name {
        None if list.places.is_empty() => writeln!(
            out,
            "The list has no entry yet. Fill it in as its first lines explain: {}",
            path.display()
        )?,
        None => {
            for place in &list.places {
                writeln!(
                    out,
                    "{}- {}",
                    "  ".repeat(place.around.len()),
                    place.line(today)
                )?;
            }
            writeln!(out, "\nHow to reach one: undercar environment NAME")?;
        }
        Some(name) => {
            let found = list.find(name);
            if found.is_empty() {
                let names: Vec<_> = list.places.iter().map(Place::path).collect();
                let mut out = match names.is_empty() {
                    true => format!("the list in {} has no entry", path.display()),
                    false => format!("the list has no {name}. It has {}", names.join(", ")),
                };
                for fault in &list.faults {
                    write!(out, "\nTo put right in the file: {fault}")?;
                }
                return Err(out.into());
            }
            for place in found {
                show(&mut out, &list, place, today)?;
            }
        }
    }
    if !list.places.is_empty() {
        writeln!(
            out,
            "\nPrivate, from {}. Only names may go into code, notes, commits or pull requests. If you find that something is different, correct it there and set checked: to {today}.",
            path.display()
        )?;
    }
    let faults: Vec<_> = list.faults.into_iter().chain(exposed()?).collect();
    if !faults.is_empty() {
        writeln!(out, "\nTo put right in the file:")?;
        faults.iter().try_for_each(|f| writeln!(out, "- {f}"))?;
    }
    Ok(out)
}

fn show(out: &mut String, list: &List, place: &Place, today: Date) -> Result<()> {
    writeln!(out, "{} ({})", place.path(), place.age(today))?;
    for (field, text) in &place.fields {
        if *field != "checked" {
            let text = text.as_deref().unwrap_or("left out, see below");
            writeln!(out, "  {field}: {}", text.replace('\n', "\n    "))?;
        }
    }
    // What holds for the server also holds for what is inside it.
    for end in (1..=place.around.len()).rev() {
        let (name, around) = place.around[..end].split_last().ok_or("expected a name")?;
        let mut all = list.places.iter();
        let Some(outer) = all.find(|p| p.name == *name && p.around == around) else {
            continue;
        };
        for field in ["care", "needs"] {
            if let Some(text) = outer.get(field) {
                writeln!(
                    out,
                    "  {field}, for all of {name}: {}",
                    text.replace('\n', "\n    ")
                )?;
            }
        }
        if end == place.around.len() && place.get("reach").is_none() {
            writeln!(
                out,
                "  reach: not said. See undercar environment {}",
                outer.path()
            )?;
        }
    }
    let path: Vec<_> = place.around.iter().chain([&place.name]).cloned().collect();
    let inside: Vec<_> = list.places.iter().filter(|p| p.around == path).collect();
    if !inside.is_empty() {
        writeln!(out, "  inside:")?;
        for one in inside {
            writeln!(out, "  - {}", one.line(today))?;
        }
    }
    Ok(())
}

/// Writes the template to fill in. An existing file stays as it is.
pub fn new() -> Result<String> {
    let path = path()?;
    fs::create_dir_all(path.parent().ok_or("expected a folder")?)?;
    let mut file = fs::File::options();
    file.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut file, 0o600);
    match file.open(&path) {
        Ok(mut file) => file.write_all(TEMPLATE.as_bytes())?,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            return Err(format!("{} is already there", path.display()).into());
        }
        Err(e) => return Err(format!("cannot write {}: {e}", path.display()).into()),
    }
    let mut out = format!(
        "{}\nOnly you can read it. Its first lines say what goes in, and what never does. An agent can fill it in with you.\n",
        path.display()
    );
    for fault in exposed()? {
        writeln!(out, "Careful: {fault}")?;
    }
    Ok(out)
}

/// Whether a text holds this word where `before` and `after` can stand around it.
fn holds(text: &str, word: &str, before: fn(char) -> bool, after: fn(char) -> bool) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let mut rest = text[at + word.len()..].chars();
        let next = rest.next();
        // A sentence can end after it, but `nas.example.net` does not name `nas`.
        let goes_on = next == Some('.') && rest.next().is_some_and(part);
        text[..at].chars().next_back().is_none_or(before)
            && next.is_none_or(|c| !part(c) && after(c))
            && !goes_on
    })
}

fn part(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '-' | '_')
}

/// Whether a message names a place, and not a folder, a web address or a tag that is called so.
fn names(text: &str, name: &str) -> bool {
    let before = |c| !part(c) && !matches!(c, '.' | '/' | '<');
    holds(text, name, before, |c| !matches!(c, '/' | '>'))
}

/// What an agent hears if the person's message names a place: only that the list knows it, and
/// once a day in each session.
pub(crate) fn named(session: &str, prompt: &str) -> Option<String> {
    const MANY: usize = 5;
    const AGAIN: Duration = Duration::from_secs(24 * 60 * 60);
    // A list that cannot be read says so when someone asks for it.
    let list = read().ok()??;
    let prompt = prompt.to_lowercase();
    let mut found = BTreeSet::new();
    for place in &list.places {
        let said = |name: &str| names(&prompt, &name.to_lowercase());
        if place.name.chars().count() > 2 && (said(&place.name) || said(&place.path())) {
            found.insert(place.name.as_str());
        }
    }
    // Only those that are named here count as told.
    let mut found = found.into_iter();
    let few = found.by_ref();
    let few = few.filter(|name| computer::untold("named-", (session, name), AGAIN).is_some());
    let few: Vec<_> = few.take(MANY).collect();
    let more = match found.len() {
        0 => "",
        _ => " and maybe more of what the message names",
    };
    (!few.is_empty()).then(|| {
        format!(
            "The person's private list of machines and services has {}{more}. How to reach it and what to be careful with: undercar environment NAME\n",
            few.join(", ")
        )
    })
}

/// Whether a text that is about to be shared holds an address from the list. If the list cannot
/// be read, nobody can tell, so that is a reason too. The answer can reach a log, so it does not
/// say which address.
pub(crate) fn leaks(text: &str) -> Option<&'static str> {
    let list = match read() {
        Ok(list) => list?,
        Err(_) => {
            return Some(
                "something private, which cannot be ruled out while the list of machines is unreadable. See undercar environment",
            );
        }
    };
    let host = || {
        let text = text.to_lowercase();
        // A longer name that ends in it gives it away too.
        let mut hosts = list.hosts.iter();
        hosts.any(|host| holds(&text, host, |c| !part(c), |_| true))
    };
    (!list.ips.is_disjoint(&ips(text)) || host()).then_some(
        "an IP address or host name from the private list of machines. See undercar environment",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_examples_of_the_template_are_right_and_not_taken_for_real() {
        let list = List::parse(TEMPLATE).unwrap();
        assert!(list.places.is_empty() && list.faults.is_empty());
        // Or nobody with a new list could share a note with the address of an example.
        assert!(list.ips.is_empty() && list.hosts.is_empty());
        let (_, examples) = TEMPLATE.split_once("\nplaces:\n").unwrap();
        let filled: String = examples
            .lines()
            .filter(|l| l.starts_with("#  "))
            .map(|l| format!("{}\n", &l[1..]))
            .collect();
        let list = List::parse(&format!("places:\n{filled}")).unwrap();
        assert_eq!(list.faults, [""; 0]);
        let names: Vec<_> = list.places.iter().map(Place::path).collect();
        let expected = ["acme-cloud", "acme-cloud/acme-db", "homelab"];
        assert_eq!(names[..3], expected);
        // Each field is explained and stands in an example.
        for field in FIELDS {
            assert!(TEMPLATE.contains(&format!("\n#   {field} ")), "{field}");
            assert!(
                list.places.iter().any(|p| p.get(field).is_some()),
                "{field}"
            );
        }
    }

    #[test]
    fn a_password_is_seen_and_words_about_one_are_not() {
        for bad in [
            "https://me:hunter2@nas",
            "https://:hunter2@nas",
            "sshpass -p hunter2 ssh nas",
            "PGPASSWORD=hunter2 psql",
            "mysql --password hunter2",
            "mysql -u root -phunter2",
            "curl -u me:hunter2 nas",
            "curl -u me:123456 nas",
            "curl --user=me:123456 nas",
            "curl -u 1000:hunter2 nas",
            "Authorization: Bearer hunter2hunter2",
            "password: hunter2",
            "pw: hunter2",
            "api_key=hunter2",
        ] {
            assert!(password(bad), "{bad}");
        }
        for good in [
            "1Password, entry \"Proxmox\"",
            "1Password: entry Proxmox",
            "the password is in the safe",
            "ssh -p 2222 me@nas",
            "https://nas:8006",
            "docker run -u 1000 -p 80:80 app",
            "docker run -u 1000:1000 app",
            "docker run --user=1000:1000 app",
            "mysql -h nas -P3306",
        ] {
            assert!(!password(good), "{good}");
        }
    }

    #[test]
    fn a_message_names_a_place_only_as_a_word_of_its_own() {
        for text in ["put it on the nas.", "the nas, please", "ssh me@nas", "nas"] {
            assert!(names(text, "nas"), "{text}");
        }
        for text in [
            "nas.example.net",
            "a nas-tool",
            "fix src/nas/main.rs",
            "https://nas/x",
            "<nas>",
        ] {
            assert!(!names(text, "nas"), "{text}");
        }
    }

    #[test]
    fn addresses_are_found_however_they_are_written() {
        let one = |text: &str| {
            ips(text)
                .into_iter()
                .map(|ip| ip.to_string())
                .collect::<Vec<_>>()
        };
        for text in [
            "at\\n10.0.0.5.",
            "ssh -L 8080:10.0.0.5:80 gate",
            "me@10.0.0.5:22",
            "10.0.0.5/24",
            "::ffff:10.0.0.5",
        ] {
            assert_eq!(one(text), ["10.0.0.5"], "{text}");
        }
        assert_eq!(one("10.0.0.5-10.0.0.9"), ["10.0.0.5", "10.0.0.9"]);
        assert_eq!(one("[FD00:0:0:0:0:0:0:1]:80"), ["fd00::1"]);
        assert_eq!(one("1.2.3 at 12:30:45, 127.0.0.1, 1.2.3.4.5"), [""; 0]);
        for text in ["IP:fd00::1", "node:fd00::1", "(fd00::1)"] {
            assert!(one(text).contains(&"fd00::1".into()), "{text}");
        }
        let names: Vec<_> =
            hosts("https://me@Nas.example.net:80/README.md, *.home.example.net v8.2.1").collect();
        assert_eq!(names, ["nas.example.net", "home.example.net"]);
        let names: Vec<_> =
            hosts("pve (nas.example.net), i.e. a.example.net;b.example.net").collect();
        assert_eq!(names, ["nas.example.net", "a.example.net", "b.example.net"]);
    }
}
