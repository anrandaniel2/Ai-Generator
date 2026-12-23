pluginManagement {
    repositories {
        google()
        // Google's mirror of Maven Central, which turns busy CI machines away
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositories {
        google()
        // Google's mirror of Maven Central, which turns busy CI machines away
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
        mavenCentral()
    }
}
rootProject.name = "RobloxCreator"
include(":app")
