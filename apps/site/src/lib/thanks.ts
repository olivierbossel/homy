/** The supporters of Element-3-Labs, as `/api/board` answers them. */
export type Supporter = { name: string; avatar: string; url: string };
export type Board = { supporters: Supporter[]; private: number };

/** A public supporter at random, or none when the board lists nobody. */
export function pickSponsor(board: Board, random = Math.random): Supporter | null {
  const list = board.supporters ?? [];
  return list[Math.min(list.length - 1, Math.floor(random() * list.length))] ?? null;
}

/** The line under a supporter's name, public and private ones counted together. */
export function thanksLine(board: Board): string {
  const total = (board.supporters?.length ?? 0) + (board.private ?? 0);
  return total > 1
    ? `One of ${total} supporters who keep Homy and Lithium free.`
    : "The first supporter of Homy and Lithium.";
}
