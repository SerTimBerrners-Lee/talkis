import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const arch = process.argv[2] ?? "arm64-v8a";
const arm32 = arch === "armeabi-v7a";
const openHarmony = process.argv.includes("--openharmony");
const root = import.meta.dir;
const shared = join(root, "../harmony");
const folder = (openHarmony ? "ohos-" : "watch-") + (arm32 ? "arm32" : "arm64");
const project = join(root, "generated", folder);
const entry = join(project, "entry");
const main = join(entry, "src/main");
const native = join(root, "native");
const sdk = process.env.OHOS_NATIVE_HOME;
const models = process.env.TALKIS_TINYASR_DIR;

if (!sdk || !models || !["arm64-v8a", "armeabi-v7a"].includes(arch)) {
  throw new Error("Set OHOS_NATIVE_HOME and TALKIS_TINYASR_DIR, then choose arm64-v8a or armeabi-v7a");
}

const target = (arm32 ? "armv7" : "aarch64") + "-unknown-linux-ohos";
const compiler = join(sdk, "llvm/bin", process.platform === "win32" ? "clang.exe" : "clang");
const library = join(entry, "libs", arch);
const flags = arm32 ? ["-march=armv7-a", "-mfloat-abi=softfp", "-mfpu=neon"] : ["-march=armv8-a"];

function writeJson(file: string, value: object): void {
  writeFileSync(join(project, file), JSON.stringify(value, null, 2) + "\n");
}

function readConfig(file: string): Record<string, object> {
  return JSON.parse(readFileSync(join(shared, file), "utf8"));
}

execFileSync("cargo", ["build", "--release", "--locked", "--target", target], {
  cwd: native,
  stdio: "inherit",
  env: {
    ...process.env,
    TALKIS_TINYASR_DIR: resolve(models),
    CARGO_TARGET_DIR: join(native, "target"),
    CARGO_TARGET_ARMV7_UNKNOWN_LINUX_OHOS_RUSTFLAGS: "-C target-feature=-soft-float,+vfp3,+neon",
  },
});

mkdirSync(library, { recursive: true });
execFileSync(compiler, [
  "--target=" + (arm32 ? "arm-linux-ohos" : "aarch64-linux-ohos"), "--sysroot=" + join(sdk, "sysroot"),
  ...flags, "-D__MUSL__", "-fPIC", "-O2", "-shared", "-o", join(library, "libwatchasr.so"),
  join(native, "bridge.c"), join(native, "target", target, "release/libtalkis_watch_asr.a"),
  "-Wl,--gc-sections,--exclude-libs,ALL,-z,defs,-soname,libwatchasr.so", "-s", "-lace_napi.z", "-lm", "-ldl", "-lpthread",
], { stdio: "inherit" });

for (const path of [
  "AppScope", "hvigorfile.ts", "entry/hvigorfile.ts", "entry/build-profile.json5",
  "entry/src/main/resources", "entry/src/main/ets/DictationAbility.ets",
]) {
  cpSync(join(shared, path), join(project, path), { recursive: true });
}

cpSync(join(root, "ets"), join(main, "ets"), { recursive: true });
cpSync(join(root, "libwatchasr"), join(main, "cpp/types/libwatchasr"), { recursive: true });
mkdirSync(join(project, "hvigor"), { recursive: true });

writeJson("AppScope/app.json5", {
  app: { ...readConfig("AppScope/app.json5").app, versionCode: 2, versionName: "0.2.0" },
});
const product = openHarmony
  ? { name: "default", compatibleSdkVersion: 18, targetSdkVersion: 23, compileSdkVersion: 23, runtimeOS: "OpenHarmony" }
  : { name: "default", compatibleSdkVersion: "5.1.0(18)", targetSdkVersion: "6.1.0(23)", runtimeOS: "HarmonyOS" };
const profile = join(project, "build-profile.json5");

// Regenerating the lab must not replace a developer's local signing setup.
if (!existsSync(profile)) {
  const config = readConfig("build-profile.json5");
  writeJson("build-profile.json5", { ...config, app: { ...config.app, products: [product] } });
}
writeJson("oh-package.json5", { modelVersion: "6.1.0", dependencies: {} });
writeJson("hvigor/hvigor-config.json5", { modelVersion: "6.1.0", dependencies: {} });
writeJson("entry/oh-package.json5", {
  name: "entry", version: "0.2.0", dependencies: { "libwatchasr.so": "file:./src/main/cpp/types/libwatchasr" },
});

// The CLI-only SDK does not include ohpm. The only package is our own declaration.
if (openHarmony) {
  cpSync(join(root, "libwatchasr"), join(entry, "oh_modules/libwatchasr.so"), { recursive: true });
}

writeJson("entry/src/main/resources/base/element/string.json", {
  string: [
    { name: "record_reason", value: "Для распознавания речи на часах" },
    { name: "bluetooth_reason", value: "Для отправки текста на выбранный компьютер" },
  ],
});

const usedScene = { abilities: ["DictationAbility"], when: "inuse" };
writeJson("entry/src/main/module.json5", {
  module: {
    ...readConfig("entry/src/main/module.json5").module,
    requestPermissions: [
      { name: "ohos.permission.MICROPHONE", reason: "$string:record_reason", usedScene },
      { name: "ohos.permission.ACCESS_BLUETOOTH", reason: "$string:bluetooth_reason", usedScene },
    ],
  },
});
console.log("Open the prepared DevEco Studio project at", project);
