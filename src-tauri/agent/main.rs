use publishing_workbench::agent::{protocol, run};
use rmcp::ServiceExt;
#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let tool = args.next().unwrap_or_default();
    if tool == "serve" {
        let Ok(server) = protocol::Workbench.serve(rmcp::transport::stdio()).await else {
            std::process::exit(1)
        };
        let _ = server.waiting().await;
        return;
    }
    let input =
        serde_json::from_str(&args.next().unwrap_or_else(|| "{}".into())).unwrap_or_default();
    let result = if tool == "external" {
        protocol::external(input).await
    } else {
        run(&tool, input, false)
    };
    match result {
        Ok(value) => println!("{value}"),
        Err(code) => {
            println!("{}", serde_json::json!({"error":{"code":code}}));
            std::process::exit(1)
        }
    }
}
