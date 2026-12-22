#!/bin/bash
set -e
bash tools/build-native.sh arm64-v8a x86_64
ls -la android/app/src/main/jniLibs/*
cd android
gradle --no-daemon -q assembleDebug
ls -la app/build/outputs/apk/*/
