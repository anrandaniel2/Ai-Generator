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
        versionCode = 2
        versionName = "0.2.0"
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
    implementation(platform("androidx.compose:compose-bom:2026.08.00"))
    implementation("androidx.compose.material3:material3:1.5.0-alpha26")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.activity:activity-compose:1.12.4")
    implementation("androidx.core:core-ktx:1.17.0")
    implementation("androidx.graphics:graphics-shapes:1.0.1")
}

// tools/build-native.sh puts the Rust library here.
tasks.named("preBuild") {
    doFirst {
        check(file("src/main/jniLibs").exists()) { "Run tools/build-native.sh first: the app's engine is a Rust library." }
    }
}
