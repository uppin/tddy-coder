//! Generates the client half of the protocols the e2e rigs speak from the `.proto` files of the programs under test.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    for (proto, root) in [
        ("tddy/v1/remote.proto", "../../tddy-service-interface/proto"),
        ("terminal.proto", "../../tddy-service-interface/proto"),
        ("rpc_envelope.proto", "../../tddy-rpc/proto"),
    ] {
        tonic_build::configure()
            .build_server(false)
            .build_client(true)
            .compile_protos(&[format!("{root}/{proto}")], &[root.to_string()])?;
    }
    Ok(())
}
