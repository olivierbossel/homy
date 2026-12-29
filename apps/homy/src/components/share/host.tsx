import { lazy, Suspense } from "react";
import { useSharing } from "./store";

const ShareWindow = lazy(() => import("./window").then((m) => ({ default: m.ShareWindow })));

/** The Share window, opened from anywhere with `openShare`. */
export function ShareHost() {
  const item = useSharing((s) => s.item);
  return (
    <Suspense>
      {item && <ShareWindow item={item} onClose={() => useSharing.setState({ item: null })} />}
    </Suspense>
  );
}
