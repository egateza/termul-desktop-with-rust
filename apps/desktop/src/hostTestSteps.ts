import type { Messages } from "./i18n";
import type { HostTestResult, ReachedHost } from "./ipc";

/** `running` = langkah yang sedang dikerjakan. Langkah yang tidak sempat dikerjakan tidak ditampilkan. */
export type StepMark = "pending" | "running" | "ok" | "warn" | "fail";

export interface Step {
  mark: StepMark;
  text: string;
}

export interface TestView {
  /** `null` selama tes berjalan. */
  title: { mark: "ok" | "warn" | "fail"; text: string } | null;
  steps: Step[];
}

interface Input {
  /** Server di rute, dari jump host terjauh. Kosong sampai Rust mengirimnya. */
  hops: string[];
  /** Server yang sudah tercapai, sebanyak yang sudah boleh ditampilkan. */
  reached: ReachedHost[];
  /** `null` selama tes berjalan, atau selama langkah sebelumnya masih ditampilkan. */
  result: HostTestResult | null;
  username: string;
  hasSudo: boolean;
}

/**
 * Langkah tes untuk ditampilkan: satu untuk setiap server di rute, lalu login, lalu menutup sesi. Selama tes berjalan,
 * langkah pertama yang belum selesai ditandai `running`.
 */
export function testView(t: Messages["test"], input: Input): TestView {
  const { hops, reached, result, username } = input;
  const hopSteps: Step[] = hops.map((address, index) => {
    const hop = reached[index];
    return hop
      ? { mark: "ok", text: t.reached(hop.address, hop.millis) }
      : { mark: "pending", text: t.connecting(address) };
  });
  const login: Step = { mark: "pending", text: t.loggingIn(username) };
  const close: Step = { mark: "pending", text: t.closing };

  if (!result) {
    const steps = [...hopSteps, login, close];
    const running = steps.find(({ mark }) => mark === "pending");
    if (running) {
      running.mark = "running";
    }
    return { title: null, steps };
  }

  // Pesan hasil akhirnya sudah menyebut alamat server yang bermasalah.
  const done = hopSteps.slice(0, reached.length);
  const { outcome } = result;
  switch (outcome.kind) {
    case "signedIn": {
      const steps: Step[] = [
        ...done,
        { mark: "ok", text: t.signedIn(username, outcome.password) },
        { mark: "ok", text: t.closed },
      ];
      if (input.hasSudo) {
        steps.push({ mark: "warn", text: t.sudoNotTested });
      }
      return { title: { mark: "ok", text: t.works }, steps };
    }
    case "newHostKey":
      return {
        title: { mark: "warn", text: t.notTested },
        steps: [...done, { mark: "warn", text: t.newHostKey(outcome.host, outcome.fingerprint) }],
      };
    case "secretMissing":
      return {
        title: { mark: "warn", text: t.notTested },
        steps: [...done, { mark: "warn", text: t.secretMissing(outcome.address) }],
      };
    case "failed":
      return {
        title: { mark: "fail", text: t.failed[outcome.stage] },
        steps: [
          ...done,
          { mark: "fail", text: outcome.message },
          { mark: "warn", text: t.hints[outcome.stage] },
        ],
      };
  }
}
