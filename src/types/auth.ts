export type VaultProvider = "bitwarden" | "keepass";

export type ServerRegion = "officialUs" | "officialEu" | "selfHosted";

export interface LoginPayload {
  email: string;
  masterPassword: string;
  region: ServerRegion;
  customServerUrl?: string;
  twoFactorCode?: string;
  newDeviceOtp?: string;
}

export interface KeePassPayload {
  path: string;
  masterPassword: string;
  keyfilePath?: string;
}

export interface AuthStatus {
  isLoggedIn: boolean;
  isLocked: boolean;
  provider: VaultProvider;
  email: string | null;
  serverUrl: string | null;
  kdbxPath: string | null;
}

export interface BackendError {
  errorKey: string;
  message: string;
}
