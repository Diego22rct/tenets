#[test]
fn recorded_cases() {
    trycmd::TestCases::new()
        .register_bin("index", std::path::Path::new(env!("CARGO_BIN_EXE_tenets")))
        .case("../app-cases/*.toml");
}
