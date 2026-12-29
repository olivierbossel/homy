import { type Contact, initials, useContactPhoto } from "@homy/core";
import { Building2 } from "lucide-react";
import { useObjectUrl } from "@/components/file-preview";
import { tileStyle } from "@/lib/modules";
import { cn } from "@/lib/utils";

const SIZES = {
  md: "size-10 text-sm [&_svg]:size-4",
  lg: "size-16 text-xl [&_svg]:size-7",
  xl: "size-24 text-3xl [&_svg]:size-9",
} as const;

/** A contact's photo, or its initials (a building for an organisation). */
export function Avatar({
  c,
  size = "md",
  preview,
}: {
  c: Pick<Contact, "name" | "kind"> & Partial<Pick<Contact, "id" | "photo_etag">>;
  size?: keyof typeof SIZES;
  /** Another image shown instead: one picked but not uploaded yet, or a visitor's. */
  preview?: string;
}) {
  const photo = useContactPhoto(c.id ?? null, c.photo_etag);
  const url = useObjectUrl(photo.data);
  const src = preview ?? url;
  if (src) {
    return (
      <img
        src={src}
        alt=""
        loading="lazy"
        aria-hidden
        className={cn("shrink-0 rounded-full object-cover", SIZES[size])}
      />
    );
  }
  return (
    <span
      className={cn("tile shrink-0 rounded-full font-medium", SIZES[size])}
      style={tileStyle("contacts")}
      aria-hidden
    >
      {c.kind === "organization" ? <Building2 strokeWidth={1.75} /> : initials(c.name)}
    </span>
  );
}
