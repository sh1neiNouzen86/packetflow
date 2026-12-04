#!/usr/bin/env bash
# Reproducible JVM unit-test harness for the Android Feed core.
# Downloads pinned tooling once into apps/feed-android/.jvm-tools (untracked),
# compiles the pure-Kotlin net/vpn sources (no Android imports), then runs
# the accepted 55 JVM tests with JUnitCore, including TcpForwarder and its
# 7 tests. --with-tcp remains accepted for compatibility but is no longer needed.
# Requires: curl, tar, unzip, sha256sum, internet. Linux aarch64.
set -euo pipefail
SCRIPT_DIR=$(cd $(dirname $0) && pwd)
TOOLS_DIR=$SCRIPT_DIR/.jvm-tools
DL=$TOOLS_DIR/downloads
OUT_MAIN=$TOOLS_DIR/out-main
OUT_TEST=$TOOLS_DIR/out-test
JDK_URL='https://github.com/adoptium/temurin21-binaries/releases/download/jdk-21.0.13.1%2B2/OpenJDK21U-jdk_aarch64_linux_hotspot_21.0.13.1_2.tar.gz'
KOTLIN_URL='https://github.com/JetBrains/kotlin/releases/download/v2.3.21/kotlin-compiler-2.3.21.zip'
JUNIT_URL='https://repo.maven.apache.org/maven2/junit/junit/4.13.2/junit-4.13.2.jar'
HAMCREST_URL='https://repo.maven.apache.org/maven2/org/hamcrest/hamcrest-core/1.3/hamcrest-core-1.3.jar'
JUNIT_SHA='8e495b634469d64fb8acfa3495a065cbacc8a0fff55ce1e31007be4c16dc57d3'
HAMCREST_SHA='66fdef91e9739348df7a096aa384a5685f4e875584cce89386a7a47251c4d8e9'
WITH_TCP=1
if [ $# -eq 1 ] && [ $1 = '--with-tcp' ]; then WITH_TCP=1; fi
if [ $# -gt 1 ]; then echo 'usage: run-jvm-tests.sh [--with-tcp]'; exit 2; fi
mkdir -p $DL $OUT_MAIN $OUT_TEST
JDK_TAR=$DL/jdk-21.0.13.1+2.tar.gz
KOTLIN_ZIP=$DL/kotlin-compiler-2.3.21.zip
JUNIT_JAR=$DL/junit-4.13.2.jar
HAMCREST_JAR=$DL/hamcrest-core-1.3.jar
if [ ! -f $JDK_TAR ]; then curl -fsSL -o $JDK_TAR $JDK_URL; fi
if [ ! -f $KOTLIN_ZIP ]; then curl -fsSL -o $KOTLIN_ZIP $KOTLIN_URL; fi
if [ ! -f $JUNIT_JAR ]; then curl -fsSL -o $JUNIT_JAR $JUNIT_URL; fi
if [ ! -f $HAMCREST_JAR ]; then curl -fsSL -o $HAMCREST_JAR $HAMCREST_URL; fi
ACTUAL_JUNIT=$(sha256sum $JUNIT_JAR | cut -d ' ' -f 1)
ACTUAL_HAMCREST=$(sha256sum $HAMCREST_JAR | cut -d ' ' -f 1)
if [ $ACTUAL_JUNIT != $JUNIT_SHA ]; then echo 'junit sha256 mismatch'; exit 1; fi
if [ $ACTUAL_HAMCREST != $HAMCREST_SHA ]; then echo 'hamcrest sha256 mismatch'; exit 1; fi
JDK_DIR=$TOOLS_DIR/jdk-21.0.13.1+2
KOTLIN_DIR=$TOOLS_DIR/kotlinc
if [ ! -d $JDK_DIR ]; then tar -xzf $JDK_TAR -C $TOOLS_DIR; fi
if [ ! -d $KOTLIN_DIR ]; then unzip -q -o $KOTLIN_ZIP -d $TOOLS_DIR; fi
JAVA=$JDK_DIR/bin/java
KOTLINC=$KOTLIN_DIR/bin/kotlinc
PATH=$JDK_DIR/bin:$PATH
export PATH
$JAVA -version
$KOTLINC -version
rm -rf $OUT_MAIN $OUT_TEST
mkdir -p $OUT_MAIN $OUT_TEST
MAIN_FILES='app/src/main/java/dev/packetflow/feed/net/FlowKey.kt app/src/main/java/dev/packetflow/feed/net/IpPacket.kt app/src/main/java/dev/packetflow/feed/net/PacketCodec.kt app/src/main/java/dev/packetflow/feed/net/UdpForwarder.kt app/src/main/java/dev/packetflow/feed/vpn/BoundedPacketPump.kt app/src/main/java/dev/packetflow/feed/vpn/ProtectedSockets.kt app/src/main/java/dev/packetflow/feed/vpn/TunnelConfig.kt app/src/main/java/dev/packetflow/feed/vpn/VpnCounters.kt app/src/main/java/dev/packetflow/feed/vpn/VpnEngine.kt'
TEST_FILES='app/src/test/java/dev/packetflow/feed/net/PacketCodecTest.kt app/src/test/java/dev/packetflow/feed/net/UdpForwarderTest.kt app/src/test/java/dev/packetflow/feed/vpn/BoundedPacketPumpTest.kt app/src/test/java/dev/packetflow/feed/vpn/VpnModelTest.kt'
TEST_CLASSES='dev.packetflow.feed.net.PacketCodecTest dev.packetflow.feed.net.UdpForwarderTest dev.packetflow.feed.vpn.BoundedPacketPumpTest dev.packetflow.feed.vpn.TunnelConfigTest dev.packetflow.feed.vpn.VpnCountersTest'
if [ $WITH_TCP -eq 1 ]; then MAIN_FILES=$MAIN_FILES' app/src/main/java/dev/packetflow/feed/net/TcpForwarder.kt'; TEST_FILES=$TEST_FILES' app/src/test/java/dev/packetflow/feed/net/TcpForwarderTest.kt'; TEST_CLASSES=$TEST_CLASSES' dev.packetflow.feed.net.TcpForwarderTest'; fi
cd $SCRIPT_DIR
$KOTLINC -d $OUT_MAIN $MAIN_FILES
$KOTLINC -cp $OUT_MAIN:$JUNIT_JAR:$HAMCREST_JAR -d $OUT_TEST $TEST_FILES
$JAVA -cp $OUT_MAIN:$OUT_TEST:$KOTLIN_DIR/lib/kotlin-stdlib.jar:$JUNIT_JAR:$HAMCREST_JAR org.junit.runner.JUnitCore $TEST_CLASSES
