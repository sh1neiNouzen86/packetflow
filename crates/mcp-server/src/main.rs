use std::process::ExitCode;

fn main() -> ExitCode {
    let store_path = std::env::args()
        .nth(1)
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("PACKETFLOW_STORE_PATH").map(std::path::PathBuf::from));
    match mcp_server::run_stdio(store_path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("packetflow-mcp: {e}");
            ExitCode::FAILURE
        }
    }
}
