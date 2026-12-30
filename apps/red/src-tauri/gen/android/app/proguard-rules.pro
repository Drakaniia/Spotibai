# Add project specific ProGuard rules here.
# You can control the set of applied configuration files using the
# proguardFiles setting in build.gradle.
#
# For more details, see
#   http://developer.android.com/guide/developing/tools/proguard.html

# Keep WebView @JavascriptInterface bridges (SpotibaiInsets) and Tauri plugin/activity classes under R8.
-keepattributes *Annotation*
-keepclassmembers class * {
    @android.webkit.JavascriptInterface <methods>;
}
-keep class com.spotibai.ytm.MainActivity { *; }
-keep class com.spotibai.ytm.LoginActivity { *; }
-keep class com.spotibai.player.** { *; }
-keep class com.spotibai.securestore.** { *; }
-keep class app.tauri.** { *; }

# Uncomment this to preserve the line number information for
# debugging stack traces.
#-keepattributes SourceFile,LineNumberTable

# If you keep the line number information, uncomment this to
# hide the original source file name.
#-renamesourcefileattribute SourceFile