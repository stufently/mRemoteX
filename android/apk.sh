#!/bin/bash
set -euo pipefail
export PATH="/sdk/android-37.0:$PATH"
jar=/sdk/android-37.2/android.jar
mkdir -p target/apk/{classes,res/drawable-nodpi,res/xml,assets}
cp crates/mrx-app/windows/mremotex.png target/apk/res/drawable-nodpi/
cp android/no_transfer.xml target/apk/res/xml/
cp LICENSE target/apk/assets/
bash android/notices.sh >target/apk/assets/THIRD-PARTY-LICENSES.txt
cd target/apk
src=../../android
find classes -name "*.class" -delete
aapt2 compile --dir res -o resources.zip
aapt2 link -I "$jar" --manifest "$src/AndroidManifest.xml" -A assets -o base.apk resources.zip
javac --release 11 -classpath "$jar" -d classes "$src"/*.java
d8 --min-api 28 --lib "$jar" --output . classes/io/mremotex/*.class
zip -q -0 base.apk classes.dex lib/*/libphone.so
zipalign -f -P 16 4 base.apk aligned.apk
umask 077
if [[ ! -s debug.p12 ]]; then
    openssl rand -hex 24 >debug.pass
    keytool -genkeypair -keystore debug.p12 -storepass:file debug.pass -alias preview \
        -keyalg RSA -keysize 3072 -validity 3650 -dname CN=mRemoteX
fi
apksigner sign --ks debug.p12 --ks-pass file:debug.pass --out mRemoteX.apk aligned.apk
apksigner verify --verbose mRemoteX.apk
zipalign -c -P 16 4 mRemoteX.apk
