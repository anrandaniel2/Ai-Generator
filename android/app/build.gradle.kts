plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "io.github.anrandaniel2.robloxcreator"
    compileSdk = 37
    defaultConfig {
        applicationId = "io.github.anrandaniel2.robloxcreator"
        // Rustudio's engine needs API 28.
        minSdk = 28
        targetSdk = 35
        versionCode = 5
        versionName = "0.5.0"
    }
    // The key versions before 0.5 were signed with too, or one's own.
    signingConfigs {
        create("release") {
            storeFile = file(System.getenv("RELEASE_KEYSTORE") ?: "${System.getProperty("user.home")}/.android/debug.keystore")
            storePassword = System.getenv("RELEASE_KEYSTORE_PASSWORD") ?: "android"
            keyAlias = System.getenv("RELEASE_KEY_ALIAS") ?: "androiddebugkey"
            keyPassword = System.getenv("RELEASE_KEY_PASSWORD") ?: "android"
        }
    }
    buildTypes {
        release {
            // (native code calls the app's methods by name)
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName("release")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
        // The service Shizuku runs is spoken to through one interface.
        aidl = true
    }
}

kotlin {
    jvmToolchain(17)
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.08.00"))
    implementation("androidx.compose.material3:material3:1.5.0-alpha26")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.activity:activity-compose:1.12.4")
    implementation("androidx.core:core-ktx:1.17.0")
    implementation("androidx.graphics:graphics-shapes:1.0.1")
    implementation("dev.rikka.shizuku:api:13.1.5")
    implementation("dev.rikka.shizuku:provider:13.1.5")
}

// tools/build-native.sh puts the Rust library here.
tasks.named("preBuild") {
    doFirst {
        check(file("src/main/jniLibs").exists()) { "Run tools/build-native.sh first: the app's engine is a Rust library." }
    }
}
