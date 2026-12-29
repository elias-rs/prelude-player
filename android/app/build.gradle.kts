plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Arquitetura do Android → alvo do Rust e prefixo do compilador do NDK.
val targets = mapOf(
    "arm64-v8a" to Triple("aarch64-linux-android", "aarch64-linux-android", "AARCH64_LINUX_ANDROID"),
    "armeabi-v7a" to Triple("armv7-linux-androideabi", "armv7a-linux-androideabi", "ARMV7_LINUX_ANDROIDEABI"),
    "x86_64" to Triple("x86_64-linux-android", "x86_64-linux-android", "X86_64_LINUX_ANDROID"),
)
val minApi = 26

android {
    namespace = "app.auralis"
    compileSdk = 36
    buildToolsVersion = "36.0.0"
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "app.preludeplayer"
        minSdk = minApi
        targetSdk = 36
        versionCode = 4
        versionName = "1.1.2"
    }
    buildTypes {
        release {
            // Chave de teste deste PC: instala por cima das versões de teste. Para publicar
            // em loja, crie uma chave própria antes; depois ela não pode mais mudar.
            signingConfig = signingConfigs.getByName("debug")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true; buildConfig = true }
    // O alerta vale para FragmentActivity; o app só usa ComponentActivity.
    lint { disable += "InvalidFragmentVersionForActivityResult" }
    // Um APK por arquitetura: a libVLC é grande e cada aparelho só usa uma.
    splits { abi { isEnable = true; reset(); include(*targets.keys.toTypedArray()); isUniversalApk = false } }
}

kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.10.01"))
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.animation:animation")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.activity:activity-compose:1.11.0")
    implementation("androidx.media3:media3-session:1.8.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
    // Codecs e reprodução do VLC
    implementation("org.videolan.android:libvlc-all:3.7.8")
    // Exigido pelo código gerado pelo UniFFI
    implementation("net.java.dev.jna:jna:5.18.1@aar")
}

// ---------- Núcleo em Rust ----------

val rustRoot = rootDir.parentFile
val rustLibs = layout.buildDirectory.dir("rustJniLibs")
android.sourceSets["main"].jniLibs.srcDir(rustLibs)

val cargoBuild = targets.map { (abi, t) ->
    val (rust, clang, env) = t
    tasks.register<Exec>("cargo-$abi") {
        group = "rust"
        workingDir = rustRoot
        val windows = System.getProperty("os.name").startsWith("Windows")
        val host = if (windows) "windows-x86_64" else if (System.getProperty("os.name").startsWith("Mac")) "darwin-x86_64" else "linux-x86_64"
        val bin = android.sdkDirectory.resolve("ndk/${android.ndkVersion}/toolchains/llvm/prebuilt/$host/bin")
        val cc = bin.resolve("$clang$minApi-clang" + if (windows) ".cmd" else "")
        val home = System.getenv("CARGO_HOME") ?: (System.getProperty("user.home") + "/.cargo")
        val cargo = File(home, "bin/cargo" + if (windows) ".exe" else "")
        environment("CARGO_TARGET_${env}_LINKER", cc.path)
        environment("CC_${rust.replace('-', '_')}", cc.path)
        environment("AR_${rust.replace('-', '_')}", bin.resolve("llvm-ar" + if (windows) ".exe" else "").path)
        // Exigência do Android 15+: páginas de 16 KB.
        // E caminhos neutros: sem isto, o nome do usuário do computador vai dentro do APK.
        val flags = listOf(
            "-Clink-arg=-Wl,-z,max-page-size=16384",
            "--remap-path-prefix=${System.getProperty("user.home")}=casa",
            "--remap-path-prefix=${rustRoot.path}=prelude",
        ).joinToString("\u001f")
        environment("CARGO_ENCODED_RUSTFLAGS", flags)
        inputs.property("flags", flags)
        commandLine(if (cargo.exists()) cargo.path else "cargo", "build", "--release", "-p", "auralis-ffi", "--lib", "--target", rust)
        inputs.dir(rustRoot.resolve("crates/auralis-core/src"))
        inputs.dir(rustRoot.resolve("crates/auralis-ffi/src"))
        inputs.files(rustRoot.resolve("Cargo.toml"), rustRoot.resolve("Cargo.lock"))
        val built = rustRoot.resolve("target/$rust/release/libauralis_ffi.so")
        val out = rustLibs.map { it.file("$abi/libauralis_ffi.so").asFile }
        outputs.file(out)
        doLast { built.copyTo(out.get(), overwrite = true) }
    }
}
tasks.named("preBuild") { dependsOn(cargoBuild) }
