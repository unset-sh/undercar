fn main() {
    #[cfg(feature = "evidence")]
    {
        let schema = "proto/undercar/knowledge/v1/record.proto";
        println!("cargo:rerun-if-changed={schema}");
        prost_build::Config::new()
            .protoc_executable(protoc_bin_vendored::protoc_bin_path().unwrap())
            .compile_protos(
                &[schema],
                &[
                    std::path::PathBuf::from("proto"),
                    protoc_bin_vendored::include_path().unwrap(),
                ],
            )
            .expect("compile knowledge v1");
    }
}
