import { useEffect, useState } from "react";
import {
  Boxes,
  Gauge,
  Gamepad2,
  LayoutDashboard,
  Library,
  PackageOpen,
  Settings,
  Info,
  Plus,
  Play,
  Cpu,
  MemoryStick,
  Monitor,
  ChevronRight,
  Search,
  WifiOff,
} from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  DeviceCodePrompt,
  Installation,
  JavaDetectionResult,
  JavaRuntime,
  LaunchProgress,
  LaunchResult,
  MinecraftAccount,
  MinecraftVersion,
  Page,
} from "./types";

const navigation: { label: Page; icon: typeof LayoutDashboard }[] = [
  { label: "Dashboard", icon: LayoutDashboard },
  { label: "Game Library", icon: Library },
  { label: "Mod Library", icon: Boxes },
  { label: "Mod Profiles", icon: PackageOpen },
  { label: "Performance", icon: Gauge },
  { label: "Resource Packs", icon: Gamepad2 },
  { label: "Settings", icon: Settings },
  { label: "About", icon: Info },
];

function App() {
  const [page, setPage] = useState<Page>("Dashboard");
  const [versions, setVersions] = useState<MinecraftVersion[]>([]);
  const [installations, setInstallations] = useState<Installation[]>([]);
  const [javaRuntimes, setJavaRuntimes] = useState<JavaRuntime[]>([]);
  const [javaScanErrors, setJavaScanErrors] = useState<string[]>([]);
  const [offline, setOffline] = useState(false);
  const [selectedInstallation, setSelectedInstallation] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [javaScanning, setJavaScanning] = useState(false);
  const [account, setAccount] = useState<MinecraftAccount | null>(null);
  const [devicePrompt, setDevicePrompt] = useState<DeviceCodePrompt | null>(null);
  const [authBusy, setAuthBusy] = useState(false);
  const [authError, setAuthError] = useState<string | null>(null);
  const [launching, setLaunching] = useState(false);
  const [launchProgress, setLaunchProgress] = useState<LaunchProgress | null>(null);
  const [launchError, setLaunchError] = useState<string | null>(null);
  const [launchMessage, setLaunchMessage] = useState<string | null>(null);

  useEffect(() => {
    refreshData();
    refreshJavaRuntimes();
    invoke<MinecraftAccount | null>("get_minecraft_account")
      .then(setAccount)
      .catch((cause) => setAuthError(String(cause)));
    let unlisten: (() => void) | undefined;
    let disposed = false;
    listen<LaunchProgress>("launch-progress", (event) => setLaunchProgress(event.payload))
      .then((stopListening) => {
        if (disposed) stopListening();
        else unlisten = stopListening;
      })
      .catch((cause) => setLaunchError(`Could not subscribe to launch progress: ${String(cause)}`));
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  async function refreshData() {
    const [versionResult, installationResult] = await Promise.allSettled([
      invoke<MinecraftVersion[]>("list_minecraft_versions"),
      invoke<Installation[]>("list_installations"),
    ]);

    const failures: string[] = [];
    if (versionResult.status === "fulfilled") {
      setVersions(versionResult.value);
      setOffline(false);
    } else {
      failures.push(`Version catalog: ${String(versionResult.reason)}`);
      setOffline(true);
    }

    if (installationResult.status === "fulfilled") {
      const refreshedInstallations = installationResult.value;
      setInstallations(refreshedInstallations);
      setSelectedInstallation((current) =>
        current && refreshedInstallations.some((item) => item.id === current)
          ? current
          : refreshedInstallations[0]?.id ?? null,
      );
    } else {
      failures.push(`Installations: ${String(installationResult.reason)}`);
    }
    setError(failures.length ? failures.join("\n") : null);
  }

  async function refreshJavaRuntimes() {
    setJavaScanning(true);
    try {
      const result = await invoke<JavaDetectionResult>("detect_java_runtimes");
      setJavaRuntimes(result.runtimes);
      setJavaScanErrors(result.errors);
    } catch (cause) {
      setJavaScanErrors([String(cause)]);
    } finally {
      setJavaScanning(false);
    }
  }

  async function beginMicrosoftSignIn() {
    setPage("Dashboard");
    setAuthError(null);
    setAuthBusy(true);
    try {
      const prompt = await invoke<DeviceCodePrompt>("begin_microsoft_sign_in");
      setDevicePrompt(prompt);
      try {
        await openUrl(prompt.verificationUri);
      } catch (cause) {
        setAuthError(`Could not open the sign-in page: ${String(cause)}`);
      }
    } catch (cause) {
      setAuthError(String(cause));
    } finally {
      setAuthBusy(false);
    }
  }

  async function completeMicrosoftSignIn() {
    setAuthError(null);
    setAuthBusy(true);
    try {
      const signedInAccount = await invoke<MinecraftAccount>("complete_microsoft_sign_in");
      setAccount(signedInAccount);
      setDevicePrompt(null);
    } catch (cause) {
      setAuthError(String(cause));
      setDevicePrompt(null);
    } finally {
      setAuthBusy(false);
    }
  }

  async function cancelMicrosoftSignIn() {
    try {
      await invoke("cancel_microsoft_sign_in");
      setDevicePrompt(null);
      setAuthBusy(false);
      setAuthError(null);
    } catch (cause) {
      setAuthError(String(cause));
    }
  }

  async function signOut() {
    try {
      await invoke("sign_out_minecraft");
      setAccount(null);
      setAuthError(null);
    } catch (cause) {
      setAuthError(String(cause));
    }
  }

  async function launchMinecraft(installation?: Installation) {
    if (!installation) {
      setLaunchError("Create a Vanilla installation before launching Minecraft.");
      return;
    }
    if (!account) {
      setLaunchError("Sign in with a Minecraft account before launching.");
      return;
    }
    setLaunching(true);
    setLaunchError(null);
    setLaunchMessage(null);
    setLaunchProgress(null);
    try {
      const result = await invoke<LaunchResult>("launch_minecraft", {
        installationId: installation.id,
      });
      setLaunchMessage(`Minecraft started for ${result.username} (process ${result.processId}).`);
    } catch (cause) {
      setLaunchError(String(cause));
    } finally {
      setLaunching(false);
    }
  }

  const activeInstallation =
    installations.find((installation) => installation.id === selectedInstallation) ??
    installations[0];

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <button className="brand" onClick={() => setPage("Dashboard")} aria-label="Nexus dashboard">
          <span className="brand-mark">N</span>
          <span>NEXUS</span>
        </button>
        <nav className="navigation" aria-label="Primary">
          {navigation.map(({ label, icon: Icon }) => (
            <button
              key={label}
              className={page === label ? "nav-item active" : "nav-item"}
              onClick={() => setPage(label)}
            >
              <Icon size={18} strokeWidth={1.8} />
              <span>{label}</span>
            </button>
          ))}
        </nav>
        <div className="account">
          <div className="avatar">NC</div>
          <div>
            <strong>{account?.username ?? "Offline session"}</strong>
            <span>{account ? "Minecraft account" : "Not signed in"}</span>
          </div>
          {account ? (
            <button className="account-action" onClick={signOut}>Sign out</button>
          ) : (
            <button className="account-action" onClick={beginMicrosoftSignIn} disabled={authBusy}>Sign in</button>
          )}
        </div>
      </aside>

      <main className="main">
        <header className="topbar">
          <div>
            <p className="eyebrow">NEXUS CLIENT</p>
            <h1>{page}</h1>
          </div>
          <div className={offline ? "status offline" : "status"}>
            {offline ? <WifiOff size={15} /> : <span className="status-dot" />}
            {offline ? "Offline mode" : "Ready"}
          </div>
        </header>

        {page === "Dashboard" && (
          <Dashboard
            activeInstallation={activeInstallation}
            selectedInstallation={selectedInstallation}
            installations={installations}
            versions={versions}
            error={error}
            account={account}
            devicePrompt={devicePrompt}
            authBusy={authBusy}
            authError={authError}
            launchError={launchError}
            launchMessage={launchMessage}
            launchProgress={launchProgress}
            launching={launching}
            onBeginSignIn={beginMicrosoftSignIn}
            onCompleteSignIn={completeMicrosoftSignIn}
            onCancelSignIn={cancelMicrosoftSignIn}
            onLaunch={() => launchMinecraft(activeInstallation)}
            onSelectInstallation={setSelectedInstallation}
            onSignOut={signOut}
            onRefresh={refreshData}
            onOpenLibrary={() => setPage("Game Library")}
          />
        )}
        {page === "Game Library" && (
          <GameLibrary
            versions={versions}
            installations={installations}
            javaRuntimes={javaRuntimes}
            onChanged={refreshData}
          />
        )}
        {page === "Settings" && (
          <SettingsPanel
            javaRuntimes={javaRuntimes}
            errors={javaScanErrors}
            scanning={javaScanning}
            onRescan={refreshJavaRuntimes}
          />
        )}
        {page !== "Dashboard" && page !== "Game Library" && page !== "Settings" && (
          <ComingSoon page={page} />
        )}
      </main>
    </div>
  );
}

function Dashboard({
  activeInstallation,
  selectedInstallation,
  installations,
  versions,
  error,
  account,
  devicePrompt,
  authBusy,
  authError,
  launchError,
  launchMessage,
  launchProgress,
  launching,
  onBeginSignIn,
  onCompleteSignIn,
  onCancelSignIn,
  onLaunch,
  onSelectInstallation,
  onSignOut,
  onRefresh,
  onOpenLibrary,
}: {
  activeInstallation?: Installation;
  selectedInstallation: string | null;
  installations: Installation[];
  versions: MinecraftVersion[];
  error: string | null;
  account: MinecraftAccount | null;
  devicePrompt: DeviceCodePrompt | null;
  authBusy: boolean;
  authError: string | null;
  launchError: string | null;
  launchMessage: string | null;
  launchProgress: LaunchProgress | null;
  launching: boolean;
  onBeginSignIn: () => void;
  onCompleteSignIn: () => void;
  onCancelSignIn: () => void;
  onLaunch: () => void;
  onSelectInstallation: (id: string) => void;
  onSignOut: () => void;
  onRefresh: () => void;
  onOpenLibrary: () => void;
}) {
  return (
    <div className="dashboard">
      <section className="hero-card">
        <div className="hero-copy">
          <p className="eyebrow">Selected installation</p>
          <h2>{activeInstallation?.name ?? "Create your first installation"}</h2>
          <p>
            {activeInstallation
              ? `Minecraft ${activeInstallation.version} · ${activeInstallation.loader}`
              : "Configure a profile and choose a supported Minecraft version."}
          </p>
          {installations.length > 1 && (
            <label className="selected-installation">
              Installation
              <select
                value={selectedInstallation ?? activeInstallation?.id ?? ""}
                onChange={(event) => onSelectInstallation(event.target.value)}
              >
                {installations.map((installation) => (
                  <option key={installation.id} value={installation.id}>
                    {installation.name} · {installation.version}
                  </option>
                ))}
              </select>
            </label>
          )}
          {error && <div className="inline-error">{error}</div>}
        </div>
        <div className="launch-availability">
          <button
            className="play-button"
            disabled={!account || !activeInstallation || activeInstallation.loader !== "Vanilla" || launching}
            title={!account ? "Sign in to launch Minecraft" : "Minecraft will be installed if needed"}
            aria-label="Launch Minecraft"
            onClick={onLaunch}
          >
            <Play size={20} fill="currentColor" />
            {launching ? "Preparing Minecraft…" : "Play"}
          </button>
          <p className="launch-notice">
            Sign in and select a Vanilla installation. Required game files download automatically.
          </p>
        </div>
      </section>

      {launchProgress && (
        <section className="launch-progress" aria-live="polite">
          <strong>{launchProgress.stage}</strong>
          {launchProgress.total > 0 && (
            <span>{launchProgress.completed.toLocaleString()} / {launchProgress.total.toLocaleString()}</span>
          )}
        </section>
      )}
      {launchMessage && <div className="launch-success" role="status">{launchMessage}</div>}
      {launchError && <div className="inline-error" role="alert">{launchError}</div>}

      <section className="panel account-panel">
        <div className="panel-heading">
          <div>
            <p className="eyebrow">Microsoft account</p>
            <h3>{account ? `Signed in as ${account.username}` : "Sign in to play"}</h3>
          </div>
          {account ? (
            <div className="account-panel-actions">
              <span className="account-state">Minecraft profile verified</span>
              <button className="text-button" onClick={onSignOut}>Sign out</button>
            </div>
          ) : !devicePrompt ? (
            <button className="primary-button compact-button" onClick={onBeginSignIn} disabled={authBusy}>
              {authBusy ? "Starting…" : "Sign in"}
            </button>
          ) : null}
        </div>
        {devicePrompt && (
          <div className="device-code-content">
            <p>{devicePrompt.message}</p>
            <div className="device-code">{devicePrompt.userCode}</div>
            <p className="settings-note">
              If the page did not open, visit <strong>{devicePrompt.verificationUri}</strong> and enter this code.
            </p>
            <div className="device-code-actions">
              <button
                className="primary-button compact-button"
                onClick={onCompleteSignIn}
                disabled={authBusy}
              >
                {authBusy ? "Waiting for sign-in…" : "I've signed in"}
              </button>
              <button className="text-button" onClick={onCancelSignIn}>Cancel</button>
            </div>
          </div>
        )}
        {authError && <div className="inline-error auth-error">{authError}</div>}
      </section>

      <div className="metric-grid">
        <Metric icon={Cpu} label="Minecraft" value={activeInstallation?.version ?? "None"} />
        <Metric icon={MemoryStick} label="Memory" value={activeInstallation ? `${activeInstallation.memoryMb} MB` : "Auto"} />
        <Metric icon={Monitor} label="Available versions" value={versions.length.toString()} />
      </div>

      <div className="content-grid">
        <section className="panel">
          <div className="panel-heading">
            <div>
              <p className="eyebrow">Library</p>
              <h3>Recent installations</h3>
            </div>
            <button className="text-button" onClick={onOpenLibrary}>
              View all <ChevronRight size={16} />
            </button>
          </div>
          {installations.length === 0 ? (
            <button className="empty-action" onClick={onOpenLibrary}>
              <Plus size={18} /> Create installation
            </button>
          ) : (
            <div className="installation-list">
              {installations.slice(0, 5).map((installation) => (
                <button key={installation.id} className="installation-row" onClick={onOpenLibrary}>
                  <span className="cube">◆</span>
                  <span>
                    <strong>{installation.name}</strong>
                    <small>{installation.version} · {installation.loader}</small>
                  </span>
                  <ChevronRight size={16} />
                </button>
              ))}
            </div>
          )}
        </section>

        <section className="panel">
          <div className="panel-heading">
            <div>
              <p className="eyebrow">Status</p>
              <h3>Client status</h3>
            </div>
            <button className="icon-button" onClick={onRefresh} aria-label="Refresh data">
              <Search size={17} />
            </button>
          </div>
          <div className="status-list">
            <StatusRow label="Backend" value="Connected" />
            <StatusRow label="Version catalog" value={versions.length ? "Available" : "Not loaded"} />
            <StatusRow label="Telemetry" value="Disabled" />
          </div>
        </section>
      </div>
    </div>
  );
}

function Metric({ icon: Icon, label, value }: { icon: typeof Cpu; label: string; value: string }) {
  return (
    <article className="metric-card">
      <Icon size={18} />
      <div>
        <span>{label}</span>
        <strong>{value}</strong>
      </div>
    </article>
  );
}

function StatusRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="status-row">
      <span>{label}</span>
      <strong><span className="status-dot" /> {value}</strong>
    </div>
  );
}

function GameLibrary({
  versions,
  installations,
  javaRuntimes,
  onChanged,
}: {
  versions: MinecraftVersion[];
  installations: Installation[];
  javaRuntimes: JavaRuntime[];
  onChanged: () => void;
}) {
  const [name, setName] = useState("");
  const [version, setVersion] = useState("");
  const [loader, setLoader] = useState<Installation["loader"]>("Vanilla");
  const [memoryMb, setMemoryMb] = useState(4096);
  const [jvmArgs, setJvmArgs] = useState("");
  const [javaPath, setJavaPath] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!version) {
      const release = versions.find((item) => item.type === "release");
      if (release) setVersion(release.id);
    }
  }, [versions, version]);

  async function createInstallationConfirmed(event: React.FormEvent) {
    event.preventDefault();
    if (!name.trim() || !version) return;
    setSaving(true);
    setError(null);
    try {
      await invoke("create_installation", {
        request: {
          name: name.trim(),
          version,
          loader,
          memoryMb,
          jvmArgs: jvmArgs.split(/\s+/).filter(Boolean),
          javaPath: javaPath || null,
        },
      });
      setName("");
      await onChanged();
    } catch (cause) {
      setError(String(cause));
    } finally {
      setSaving(false);
    }
  }

  async function removeInstallation(id: string) {
    setError(null);
    try {
      await invoke("delete_installation", { id });
      await onChanged();
    } catch (cause) {
      setError(String(cause));
    }
  }

  async function setInstallationJava(id: string, path: string) {
    setError(null);
    try {
      await invoke("set_installation_java", { id, javaPath: path || null });
      await onChanged();
    } catch (cause) {
      setError(String(cause));
    }
  }

  return (
    <div className="library-layout">
      <section className="panel form-panel">
        <div className="panel-heading">
          <div>
            <p className="eyebrow">New installation</p>
            <h3>Configure game</h3>
          </div>
        </div>
        <form onSubmit={createInstallationConfirmed} className="installation-form">
          <label>
            Name
            <input value={name} onChange={(event) => setName(event.target.value)} placeholder="Survival" />
          </label>
          <label>
            Minecraft version
            <select value={version} onChange={(event) => setVersion(event.target.value)}>
              <option value="">Select version</option>
              {versions.map((item) => (
                <option key={item.id} value={item.id}>{item.id}</option>
              ))}
            </select>
          </label>
          <label>
            Mod loader
            <select value={loader} onChange={(event) => setLoader(event.target.value as Installation["loader"])}>
              <option>Vanilla</option>
            </select>
            <small>Fabric, Forge and NeoForge installation is not available yet.</small>
          </label>
          <label>
            Memory (MB)
            <input type="number" min="1024" max="32768" step="512" value={memoryMb} onChange={(event) => setMemoryMb(Number(event.target.value))} />
          </label>
          <label>
            JVM arguments
            <input value={jvmArgs} onChange={(event) => setJvmArgs(event.target.value)} placeholder="-XX:+UseG1GC" />
          </label>
          <label>
            Java runtime
            <select value={javaPath} onChange={(event) => setJavaPath(event.target.value)}>
              <option value="">Automatic (system Java)</option>
              {javaRuntimes.map((runtime) => (
                <option key={runtime.path} value={runtime.path}>
                  Java {runtime.majorVersion} · {runtime.vendor} ({runtime.version})
                </option>
              ))}
            </select>
          </label>
          {error && <div className="inline-error">{error}</div>}
          <button className="primary-button" type="submit" disabled={saving || !name.trim() || !version}>
            {saving ? "Creating…" : "Create installation"}
          </button>
        </form>
      </section>

      <section className="panel">
        <div className="panel-heading">
          <div>
            <p className="eyebrow">Local installations</p>
            <h3>{installations.length} configurations</h3>
          </div>
        </div>
        {error && <div className="inline-error library-error">{error}</div>}
        {installations.length === 0 ? (
          <div className="empty-state">No installations yet.</div>
        ) : (
          <div className="installation-list">
            {installations.map((installation) => (
              <div key={installation.id} className="installation-row editable">
                <span className="cube">◆</span>
                <span>
                  <strong>{installation.name}</strong>
                  <small>{installation.version} · {installation.loader} · {installation.memoryMb} MB</small>
                </span>
                <select
                  className="runtime-select"
                  aria-label={`Java runtime for ${installation.name}`}
                  value={installation.javaPath ?? ""}
                  onChange={(event) => setInstallationJava(installation.id, event.target.value)}
                >
                  <option value="">Automatic Java</option>
                  {javaRuntimes.map((runtime) => (
                    <option key={runtime.path} value={runtime.path}>
                      Java {runtime.majorVersion} · {runtime.vendor}
                    </option>
                  ))}
                </select>
                <button
                  className="danger-button"
                  onClick={() => removeInstallation(installation.id)}
                  aria-label={`Delete ${installation.name}`}
                >
                  Delete
                </button>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}

function SettingsPanel({
  javaRuntimes,
  errors,
  scanning,
  onRescan,
}: {
  javaRuntimes: JavaRuntime[];
  errors: string[];
  scanning: boolean;
  onRescan: () => void;
}) {
  return (
    <section className="panel settings-panel">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Runtime management</p>
          <h3>Java installations</h3>
        </div>
        <button className="primary-button compact-button" onClick={onRescan} disabled={scanning}>
          {scanning ? "Scanning…" : "Scan again"}
        </button>
      </div>
      {javaRuntimes.length === 0 && errors.length === 0 ? (
        <div className="empty-state">
          {scanning ? "Searching standard install locations and PATH…" : "No Java runtime was found in the standard install locations or PATH."}
        </div>
      ) : (
        <div className="installation-list">
          {javaRuntimes.map((runtime) => (
            <div className="runtime-row" key={runtime.path}>
              <div className="cube"><Cpu size={15} /></div>
              <div>
                <strong>Java {runtime.majorVersion} · {runtime.vendor}</strong>
                <small>{runtime.version}</small>
                <small className="runtime-path">{runtime.path}</small>
              </div>
            </div>
          ))}
        </div>
      )}
      {errors.map((error) => <div className="inline-error settings-error" key={error}>{error}</div>)}
      <p className="settings-note">
        Java discovery runs each detected executable with <code>-version</code>. Choose a detected runtime
        when creating an installation; automatic uses the operating system's Java resolution.
      </p>
    </section>
  );
}

function ComingSoon({ page }: { page: Page }) {
  return (
    <section className="panel placeholder-page">
      <div className="placeholder-icon"><Boxes size={28} /></div>
      <h2>{page}</h2>
      <p>This subsystem is scheduled in the next implementation phase and is not a placeholder within the foundation.</p>
    </section>
  );
}

export default App;
