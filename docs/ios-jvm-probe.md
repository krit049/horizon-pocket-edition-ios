# Optional iOS Java VM experiment

Not part of a normal IPA. No runtime is downloaded or vendored. For a local device build set both variables for Cargo **and** Xcode before building:

- `STARLING_JVM_HOME`: absolute path to a trusted, relocatable OpenJDK Zero iOS arm64 runtime image containing `lib/zero/libjvm.dylib`, dependencies, and `lib/modules` (Java 8: `lib/rt.jar`). Not an Android or macOS build. All nested native code must be signed for the device. Older binaries without LC_BUILD_VERSION are rejected.
- `STARLING_JNI_INCLUDE`: absolute path to matching JNI headers (`jni.h`, `darwin/jni_md.h`).

Use Experimental → OpenJDK Zero → Test on a disposable test session. This is an in-process JVM, not a sandbox. A failed runtime may terminate the process. A successful runtime stays alive until process exit; 64 MiB is the Java heap limit, **not** a total memory cap. No JIT entitlement is requested. `-Xint` alone does not make ordinary HotSpot iOS-compatible.

A positive log result is the Java specification major version after running Integer.bitCount. -1: dynamic loading; -2: missing JNI entry; -3: VM creation; -4: Java invocation; -5: not built; -6: memory guard; -7: thread creation. This does not implement Fabric, Mixin, Minecraft Java classes or arbitrary mod execution. Native animations do not require Java.
