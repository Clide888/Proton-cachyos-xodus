use std::env;
use std::fs;
use std::io::Result;
use std::path::PathBuf;

fn main() -> Result<()> {
    // Upstream invokes protoc to compile proto/xodus/common.proto, which only
    // defines XodusMessageType. Emit the equivalent prost-generated Rust
    // directly so the Proton SDK container does not need protobuf-compiler.
    // Set PROTOC to compile the .proto file instead.
    if env::var_os("PROTOC").is_some() {
        return prost_build::compile_protos(&["./proto/xodus/common.proto"], &["./proto"]);
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    fs::write(
        out_dir.join("xodus.rs"),
        r#"#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, ::prost::Enumeration)]
#[repr(i32)]
pub enum XodusMessageType {
    Unknown = 0,
    Ping = 1,
    Pong = 2,
    MsaTokenRequest = 3,
    MsaTokenResponse = 4,
}
"#,
    )
}
