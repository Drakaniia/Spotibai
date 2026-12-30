// BotGuard PoToken minter running in the Tauri webview (SPEC §1 Q5).

import { api, type PoTokenPair } from "$lib/ipc";

interface ChallengeData {
  globalName: string;
  program: string;
  interpreterJavascript?: {
    privateDoNotAccessOrElseSafeScriptWrappedValue?: string;
  };
}

interface BgVm {
  a?: (
    program: string,
    cb: (
      asyncSnapshotFunction: (
        resolve: (r: string) => void,
        args: unknown[],
      ) => void,
    ) => void,
    flag: boolean,
    u: undefined,
    noop: () => void,
    arr: unknown[],
  ) => void;
}

type PoMinter = (id: Uint8Array) => Uint8Array | Promise<Uint8Array>;

let cachedMinter: PoMinter | null = null;
let cachedSessionId: string | null = null;
let warming: Promise<void> | null = null;

function bytesToPoToken(u8: Uint8Array): string {
  let bin = "";
  for (let i = 0; i < u8.length; i++) bin += String.fromCharCode(u8[i]!);
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_");
}

async function runBotGuard(
  challenge: ChallengeData,
): Promise<{ webPoSignalOutput: unknown[]; botguardResponse: string }> {
  const interpreterJs =
    challenge.interpreterJavascript
      ?.privateDoNotAccessOrElseSafeScriptWrappedValue;
  if (!interpreterJs) throw new Error("BotGuard: missing interpreter JS");
  new Function(interpreterJs)();

  const vm = (window as unknown as Record<string, BgVm | undefined>)[
    challenge.globalName
  ];
  if (!vm?.a) throw new Error("BotGuard: VM unavailable");

  let asyncSnapshotFn:
    ((resolve: (r: string) => void, args: unknown[]) => void) | null = null;
  vm.a(
    challenge.program,
    (snapFn) => {
      asyncSnapshotFn = snapFn;
    },
    true,
    undefined,
    () => {},
    [[], []],
  );

  await new Promise<void>((resolve, reject) => {
    let attempts = 0;
    const id = setInterval(() => {
      if (asyncSnapshotFn) {
        clearInterval(id);
        resolve();
      } else if (++attempts >= 10_000) {
        clearInterval(id);
        reject(new Error("BotGuard: timeout waiting for snapshot function"));
      }
    }, 1);
  });

  const webPoSignalOutput: unknown[] = [];
  const botguardResponse = await new Promise<string>((resolve) => {
    asyncSnapshotFn!(resolve, [
      undefined,
      undefined,
      webPoSignalOutput,
      undefined,
    ]);
  });
  return { webPoSignalOutput, botguardResponse };
}

async function ensureMinter(): Promise<{
  minter: PoMinter;
  sessionId: string;
}> {
  if (cachedMinter && cachedSessionId) {
    return { minter: cachedMinter, sessionId: cachedSessionId };
  }
  const visitor = (await api.ensureVisitorData()) ?? "spotibai-session";
  const challenge =
    (await api.fetchBotguardChallenge()) as unknown as ChallengeData;
  const { webPoSignalOutput, botguardResponse } = await runBotGuard(challenge);
  const it = await api.generateIntegrityToken(botguardResponse);

  const getMinter = webPoSignalOutput[0];
  if (typeof getMinter !== "function")
    throw new Error("BotGuard: minter factory missing");
  const rawMinter = await (
    getMinter as (token: Uint8Array) => PoMinter | Promise<PoMinter>
  )(new Uint8Array(it.token_bytes));
  if (typeof rawMinter !== "function")
    throw new Error("BotGuard: invalid minter");

  let decodedSession = visitor;
  try {
    decodedSession = decodeURIComponent(visitor);
  } catch {
    // keep raw visitorData if percent-decoding fails
  }
  cachedMinter = rawMinter;
  cachedSessionId = decodedSession;
  return { minter: rawMinter, sessionId: decodedSession };
}

/**
 * Lazily mints a session PoToken pair in the webview and hands it to Rust as a fallback
 * for web-shaped InnerTube clients. Never throws into callers.
 */
export function warmPoToken(): Promise<void> {
  if (warming) return warming;
  warming = (async () => {
    try {
      const { minter, sessionId } = await ensureMinter();
      const enc = new TextEncoder();
      const sessionU8 = await minter(enc.encode(sessionId));
      const token = bytesToPoToken(sessionU8);
      const pair: PoTokenPair = {
        streaming_data_po_token: token,
        player_request_po_token: token,
      };
      await api.playerSetPoToken(pair);
    } catch {
      // Native device clients (VISIONOS / ANDROID_VR) work without a web PoToken.
    }
  })();
  return warming;
}
