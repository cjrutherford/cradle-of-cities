# Source this to cross-compile for Android without Gradle or cargo-ndk.
SDK="${ANDROID_HOME:-$HOME/Android/Sdk}"
NDK="${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | sort -V | tail -1)}"
_LLVM="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
MIN_API=28
for _t in aarch64-linux-android x86_64-linux-android; do
  _u=${_t//-/_}
  export "CC_$_u=$_LLVM/$_t$MIN_API-clang" "CXX_$_u=$_LLVM/$_t$MIN_API-clang++" "AR_$_u=$_LLVM/llvm-ar"
  export "CARGO_TARGET_${_u^^}_LINKER=$_LLVM/$_t$MIN_API-clang"
  # Play requires 16 KB page alignment.
  export "CARGO_TARGET_${_u^^}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384"
done
