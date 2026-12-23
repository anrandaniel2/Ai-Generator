plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "io.github.anrandaniel2.robloxcreator"
    compileSdk = 36
    defaultConfig {
        applicationId = "io.github.anrandaniel2.robloxcreator"
        // Rustudio's engine needs API 28.
        minSdk = 28
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"
    }
    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
    }
}

kotlin {
    jvmToolchain(17)
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.09.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended:1.7.8")
    implementation("androidx.activity:activity-compose:1.11.0")
}

// tools/build-native.sh puts the Rust library here.
tasks.named("preBuild") {
    doFirst {
        check(file("src/main/jniLibs").exists()) { "Run tools/build-native.sh first: the app's engine is a Rust library." }
    }
}
