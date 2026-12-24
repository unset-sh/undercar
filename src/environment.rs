//! The machines and services of a person that agents may need, in one private file on the
//! computer. No repository can say these things, and none may ever hold them. So nothing here goes
//! into the log, and `leaks` keeps the addresses out of notes that are shared.
use crate::{Result, branch, connect::home, interview::today, snapshot};
use jiff::civil::Date;
use regex::Regex;
use serde_json::{Map, Value};
use std::{
    fmt::Write as _,
    fs,
    io::{ErrorKind, Write as _},
    net::IpAddr,
    path::PathBuf,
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
}

fn path() -> Result<PathBuf> {
    Ok(home()?.join("environment.yaml"))
}

/// Whether a value holds a password, which some commands and addresses can.
fn password(text: &str) -> bool {
    let inside = r"(?i)://[^/\s:@]+:[^/\s@]+@|\bsshpass\s+-p|--?(password|passwd|token|secret)[= ]\S|\w*(password|passwd|token|secret|api_?key)\s*[=:]\s*\S";
    branch::secret(text).is_some() || Regex::new(inside).is_ok_and(|r| r.is_match(text))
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
        let mut list = Self::default();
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
            name: name.replace(char::is_control, " "),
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
            // The name can be a mistake too, such as a password without a field.
            let key: String = key.chars().filter(|c| !c.is_control()).take(20).collect();
            let key = if password(&key) { "?".into() } else { key };
            self.faults.push(format!(
                "{key}: of {path} is no known field, so it is left out. The fields are {} and {INSIDE}",
                FIELDS.join(", ")
            ));
        }
        self.places.push(place);
        if let Some(more) = fields.get(INSIDE) {
            self.add(
                more,
                &[around, &[name.replace(char::is_control, " ")]].concat(),
            );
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
            "The list is still empty. Fill it in as its first lines explain: {}",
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
                return Err(match names.is_empty() {
                    true => format!("the list in {} is still empty", path.display()),
                    false => format!("the list has no {name}. It has {}", names.join(", ")),
                }
                .into());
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

/// Whether a text holds this word, not only as a part of a longer one.
fn holds(text: &str, word: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_');
    text.match_indices(word).any(|(at, _)| {
        let mut after = text[at + word.len()..].chars();
        let next = after.next();
        // A sentence can end after it, but `nas.example.net` does not name `nas`.
        let goes_on = next == Some('.') && after.next().is_some_and(part);
        !text[..at].ends_with(|c| part(c) || c == '.') && !next.is_some_and(part) && !goes_on
    })
}

/// What an agent hears if the person's message names a place: only that the list knows it.
pub(crate) fn named(prompt: &str) -> Option<String> {
    const MANY: usize = 5;
    // A list that cannot be read says so when someone asks for it.
    let list = read().ok()??;
    let prompt = prompt.to_lowercase();
    let mut names = Vec::new();
    for place in &list.places {
        let name = &place.name;
        if name.chars().count() > 2 && holds(&prompt, &name.to_lowercase()) && !names.contains(name)
        {
            names.push(name.clone());
        }
    }
    let more = names.len().saturating_sub(MANY);
    names.truncate(MANY);
    let more = match more {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    (!names.is_empty()).then(|| {
        format!(
            "The person's private list of machines and services has {}{more}. How to reach it and what to be careful with: undercar environment NAME\n",
            names.join(", ")
        )
    })
}

/// Whether a text that is about to be shared holds an address from the list. If the list cannot
/// be read, nobody can tell, so that is a reason too.
pub(crate) fn leaks(text: &str) -> Option<&'static str> {
    let list = match read() {
        Ok(list) => list?,
        Err(_) => {
            return Some(
                "something private, which cannot be ruled out while the list of machines is unreadable. See undercar environment",
            );
        }
    };
    let text = text.to_lowercase();
    let part = |c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'));
    let all = list.places.iter().flat_map(|place| {
        let of = |field: &str| place.get(field).unwrap_or_default().to_lowercase();
        // Elsewhere a name with a dot is often public, such as the page of a provider.
        let own = of("address");
        let own = own.split(part).filter(|w| w.contains('.') || ip(w));
        let others = FIELDS.map(of).join(" ");
        let others = others.split(part).filter(|w| ip(w));
        own.chain(others).map(str::to_owned).collect::<Vec<_>>()
    });
    let found = all
        .map(|word| match word.rsplit_once(':') {
            // A port, but not a part of an IPv6 address.
            Some((host, _)) if !host.contains(':') => host.to_owned(),
            _ => word.trim_matches(['.', ':']).to_owned(),
        })
        .any(|word| word.len() > 3 && holds(&text, &word));
    found.then_some("an address from the private list of machines, see undercar environment")
}

/// Whether a word is an address of a machine, with or without a port.
fn ip(word: &str) -> bool {
    let word = word.trim_matches(['.', ':']);
    let host = word.rsplit_once(':').map_or(word, |w| w.0);
    let address = word.parse().or_else(|_| host.parse::<IpAddr>());
    address.is_ok_and(|a| !a.is_loopback() && !a.is_unspecified())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_examples_of_the_template_are_right_and_not_taken_for_real() {
        let list = List::parse(TEMPLATE).unwrap();
        assert!(list.places.is_empty() && list.faults.is_empty());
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
            "sshpass -p hunter2 ssh nas",
            "PGPASSWORD=hunter2 psql",
            "mysql --password hunter2",
            "password: hunter2",
        ] {
            assert!(password(bad), "{bad}");
        }
        for good in [
            "1Password, entry \"Proxmox\"",
            "the password is in the safe",
            "ssh -p 2222 me@nas",
            "https://nas:8006",
        ] {
            assert!(!password(good), "{good}");
        }
    }

    #[test]
    fn a_name_counts_only_as_a_word_of_its_own() {
        assert!(holds("deploy it to the nas.", "nas"));
        assert!(holds("the nas, please", "nas"));
        assert!(!holds("nas.example.net", "nas") && !holds("a nas-tool", "nas"));
        assert!(!holds("210.0.0.1", "10.0.0.1") && !holds("10.0.0.12", "10.0.0.1"));
        assert!(holds("at 10.0.0.1:80", "10.0.0.1"));
    }
}
