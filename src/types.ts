export type Page =
  | "Dashboard"
  | "Game Library"
  | "Mod Library"
  | "Mod Profiles"
  | "Performance"
  | "Resource Packs"
  | "Settings"
  | "About";

export interface MinecraftVersion {
  id: string;
  type: "release" | "snapshot" | "old_beta" | "old_alpha";
  releaseTime: string;
}

export interface Installation {
  id: string;
  name: string;
  version: string;
  loader: "Vanilla" | "Fabric" | "NeoForge" | "Forge";
  memoryMb: number;
  gameDirectory: string;
  javaPath: string | null;
  jvmArgs: string[];
  lastPlayed: string | null;
  createdAt: string;
}

export interface JavaRuntime {
  path: string;
  version: string;
  majorVersion: number;
  vendor: string;
}

export interface JavaDetectionResult {
  runtimes: JavaRuntime[];
  errors: string[];
}

export interface MinecraftAccount {
  username: string;
  uuid: string;
  xuid: string;
}

export interface DeviceCodePrompt {
  userCode: string;
  verificationUri: string;
  message: string;
  expiresIn: number;
}

export interface LaunchProgress {
  stage: string;
  completed: number;
  total: number;
}

export interface LaunchResult {
  processId: number;
  username: string;
}
