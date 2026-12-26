# libshlwapi.a

An import library for one Windows system file, `shlwapi.dll`. Rust's GNU toolchain does not bring this one, and the crate
`webbrowser` asks for it. `build.rs` points the linker here. It is not used with the MSVC toolchain or on Linux.

It is `lib/libwinapi_shlwapi.a` from the crate `winapi-x86_64-pc-windows-gnu` 0.4.0, unchanged, MIT or Apache-2.0
(see `LICENSE-winapi.txt`).

    sha256  e111842c79bb11433d74b9f52d51a74ae8f78527470bfc401565847b9c59c5ba
