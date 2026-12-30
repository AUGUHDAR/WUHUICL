/** Explicit product platforms. HarmonyOS must never inherit Linux binary rules. */
export type ProductPlatform = 'windows' | 'macos' | 'linux' | 'harmonyos' | 'unsupported';
export type ProductArchitecture = 'x64' | 'arm64' | 'unsupported';
export type InstallationKind =
    | 'portable-exe'
    | 'mac-app'
    | 'appimage'
    | 'deb'
    | 'portable-directory'
    | 'hap'
    | 'development';
export interface PlatformInfo {
    platform: ProductPlatform;
    architecture: ProductArchitecture;
    installation: InstallationKind;
    systemMemoryOrganizing: boolean;
    nativeGameRuntime: 'supported' | 'requires-verification' | 'unsupported';
}
export function productPlatform(platform: string): ProductPlatform {
    const platforms: Record<string, ProductPlatform> = {
        win32: 'windows',
        darwin: 'macos',
        linux: 'linux',
        openharmony: 'harmonyos',
        ohos: 'harmonyos'
    };
    return platforms[platform] ?? 'unsupported';
}
export function productArchitecture(arch: string): ProductArchitecture {
    return arch === 'x64' || arch === 'arm64' ? arch : 'unsupported';
}
export function minecraftRuleOs(platform: string): 'windows' | 'osx' | 'linux' | 'unsupported' {
    return platform === 'win32'
        ? 'windows'
        : platform === 'darwin'
          ? 'osx'
          : platform === 'linux'
            ? 'linux'
            : 'unsupported';
}
