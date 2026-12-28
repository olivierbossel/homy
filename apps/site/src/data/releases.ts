import { REPO } from "./site";

export interface Asset {
  name: string;
  browser_download_url: string;
  size: number;
}
export interface Release {
  tag_name: string;
  html_url: string;
  assets: Asset[];
}

/** The files a release holds for the server, by computer. */
export const SERVERS = [
  {
    target: "x86_64-unknown-linux-gnu",
    label: "Linux, Intel or AMD",
    hint: "Most PCs, NAS and rented servers",
  },
  {
    target: "aarch64-unknown-linux-gnu",
    label: "Linux, ARM",
    hint: "Raspberry Pi 4 and 5, ARM servers",
  },
  {
    target: "aarch64-apple-darwin",
    label: "macOS, Apple silicon",
    hint: "Mac with an M1 chip or newer",
  },
];
export const serverFiles = (r: Release) =>
  SERVERS.flatMap((s) => {
    const asset = r.assets.find(
      (a) => a.name.startsWith("homy-server-") && a.name.endsWith(`${s.target}.tar.gz`),
    );
    return asset ? [{ ...s, asset }] : [];
  });

/** The latest release, asked once per build. None yet, or GitHub out of reach: the page says how to
 *  install from source instead. In CI an unreachable GitHub stops the build, so a deploy never loses
 *  its download links. */
export async function latest(): Promise<Release | null> {
  const token = process.env.GITHUB_TOKEN;
  const url = `${REPO.replace("https://github.com/", "https://api.github.com/repos/")}/releases/latest`;
  try {
    const res = await fetch(url, {
      headers: {
        accept: "application/vnd.github+json",
        ...(token && { authorization: `Bearer ${token}` }),
      },
      signal: AbortSignal.timeout(10_000),
    });
    if (res.status === 404) return null;
    if (!res.ok) throw new Error(`GitHub answered ${res.status}`);
    return (await res.json()) as Release;
  } catch (e) {
    if (process.env.CI) throw e;
    console.warn(`releases: ${e instanceof Error ? e.message : e}`);
    return null;
  }
}
