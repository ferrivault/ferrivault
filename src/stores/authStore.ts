import { create } from "zustand";
import {
  apiCreateKeePass,
  apiGetAuthStatus,
  apiLockVault,
  apiLogin,
  apiLogout,
  apiOpenKeePass,
  apiUnlockVault,
  isTauriRuntime,
} from "../lib/tauri";
import type {
  KeePassPayload,
  LoginPayload,
  ServerRegion,
  VaultProvider,
} from "../types/auth";
import type { VaultSnapshot } from "../types/vault";

const SERVER_PREF_KEY = "ferrivault_server_prefs";

interface SavedServerPrefs {
  provider: VaultProvider;
  email: string;
  region: ServerRegion;
  customServerUrl: string;
  kdbxPath: string;
  kdbxKeyfilePath: string;
}

function loadServerPrefs(): SavedServerPrefs {
  try {
    const raw = localStorage.getItem(SERVER_PREF_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<SavedServerPrefs>;
      return {
        provider: parsed.provider ?? "bitwarden",
        email: parsed.email ?? "",
        region: parsed.region ?? "officialUs",
        customServerUrl: parsed.customServerUrl ?? "",
        kdbxPath: parsed.kdbxPath ?? "",
        kdbxKeyfilePath: parsed.kdbxKeyfilePath ?? "",
      };
    }
  } catch {
    // Ignore storage errors
  }
  return {
    provider: "bitwarden",
    email: "",
    region: "officialUs",
    customServerUrl: "",
    kdbxPath: "",
    kdbxKeyfilePath: "",
  };
}

interface AuthState {
  isLoggedIn: boolean;
  isLocked: boolean;
  isLoading: boolean;
  provider: VaultProvider;
  email: string;
  serverUrl: string;
  region: ServerRegion;
  customServerUrl: string;
  kdbxPath: string;
  kdbxKeyfilePath: string;
  checkStatus: () => Promise<void>;
  login: (payload: LoginPayload) => Promise<VaultSnapshot>;
  openKeePass: (payload: KeePassPayload) => Promise<VaultSnapshot>;
  createKeePass: (payload: KeePassPayload) => Promise<VaultSnapshot>;
  unlock: (masterPassword: string) => Promise<VaultSnapshot>;
  lock: () => Promise<void>;
  logout: () => Promise<void>;
  markLockedFromBackend: () => void;
}

export const useAuthStore = create<AuthState>((set) => {
  const prefs = loadServerPrefs();

  return {
    isLoggedIn: false,
    isLocked: true,
    isLoading: false,
    provider: prefs.provider,
    email: prefs.email,
    serverUrl: "",
    region: prefs.region,
    customServerUrl: prefs.customServerUrl,
    kdbxPath: prefs.kdbxPath,
    kdbxKeyfilePath: prefs.kdbxKeyfilePath,

    checkStatus: async () => {
      if (!isTauriRuntime()) return;
      try {
        const status = await apiGetAuthStatus();
        set((state) => ({
          isLoggedIn: status.isLoggedIn,
          isLocked: status.isLocked,
          provider: status.provider ?? state.provider,
          email: status.email ?? state.email,
          serverUrl: status.serverUrl ?? state.serverUrl,
          kdbxPath: status.kdbxPath ?? state.kdbxPath,
        }));
      } catch {
        // Ignore status check error during startup
      }
    },

    login: async (payload: LoginPayload) => {
      set({ isLoading: true });
      try {
        try {
          localStorage.setItem(
            SERVER_PREF_KEY,
            JSON.stringify({
              provider: "bitwarden",
              email: payload.email,
              region: payload.region,
              customServerUrl: payload.customServerUrl ?? "",
              kdbxPath: prefs.kdbxPath,
              kdbxKeyfilePath: prefs.kdbxKeyfilePath,
            })
          );
        } catch {
          // Ignore storage error
        }

        const snapshot = await apiLogin(payload);
        set({
          isLoggedIn: true,
          isLocked: false,
          isLoading: false,
          provider: "bitwarden",
          email: snapshot.email,
          serverUrl: snapshot.serverUrl,
          region: payload.region,
          customServerUrl: payload.customServerUrl ?? "",
        });
        return snapshot;
      } catch (err) {
        set({ isLoading: false });
        throw err;
      }
    },

    openKeePass: async (payload: KeePassPayload) => {
      set({ isLoading: true });
      try {
        try {
          localStorage.setItem(
            SERVER_PREF_KEY,
            JSON.stringify({
              provider: "keepass",
              email: prefs.email,
              region: prefs.region,
              customServerUrl: prefs.customServerUrl,
              kdbxPath: payload.path,
              kdbxKeyfilePath: payload.keyfilePath ?? "",
            })
          );
        } catch {
          // Ignore storage error
        }

        const snapshot = await apiOpenKeePass(payload);
        set({
          isLoggedIn: true,
          isLocked: false,
          isLoading: false,
          provider: "keepass",
          email: snapshot.email,
          serverUrl: snapshot.serverUrl,
          kdbxPath: payload.path,
          kdbxKeyfilePath: payload.keyfilePath ?? "",
        });
        return snapshot;
      } catch (err) {
        set({ isLoading: false });
        throw err;
      }
    },

    createKeePass: async (payload: KeePassPayload) => {
      set({ isLoading: true });
      try {
        try {
          localStorage.setItem(
            SERVER_PREF_KEY,
            JSON.stringify({
              provider: "keepass",
              email: prefs.email,
              region: prefs.region,
              customServerUrl: prefs.customServerUrl,
              kdbxPath: payload.path,
              kdbxKeyfilePath: payload.keyfilePath ?? "",
            })
          );
        } catch {
          // Ignore storage error
        }

        const snapshot = await apiCreateKeePass(payload);
        set({
          isLoggedIn: true,
          isLocked: false,
          isLoading: false,
          provider: "keepass",
          email: snapshot.email,
          serverUrl: snapshot.serverUrl,
          kdbxPath: payload.path,
          kdbxKeyfilePath: payload.keyfilePath ?? "",
        });
        return snapshot;
      } catch (err) {
        set({ isLoading: false });
        throw err;
      }
    },

    unlock: async (masterPassword: string) => {
      set({ isLoading: true });
      try {
        const snapshot = await apiUnlockVault(masterPassword);
        set({
          isLoggedIn: true,
          isLocked: false,
          isLoading: false,
          email: snapshot.email,
          serverUrl: snapshot.serverUrl,
        });
        return snapshot;
      } catch (err) {
        set({ isLoading: false });
        throw err;
      }
    },

    lock: async () => {
      if (isTauriRuntime()) {
        await apiLockVault();
      }
      set({ isLocked: true });
    },

    logout: async () => {
      if (isTauriRuntime()) {
        await apiLogout();
      }
      set({ isLoggedIn: false, isLocked: true });
    },

    markLockedFromBackend: () => {
      set({ isLocked: true });
    },
  };
});
