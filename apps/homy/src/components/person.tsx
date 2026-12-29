import { type Contact, initials, useContactPhoto, useMemberPhoto } from "@homy/core";
import { type ComponentProps, type ReactNode, useId, useRef, useState } from "react";
import { useObjectUrl } from "@/components/file-preview";
import { Avatar, AvatarFallback, AvatarImage } from "@/components/ui/avatar";
import { Input } from "@/components/ui/input";
import { Popover, PopoverAnchor, PopoverContent } from "@/components/ui/popover";
import { SelectItem } from "@/components/ui/select";

/** Someone's picture, or their initials. The name is written beside it, so it isn't read out. */
export function Picture({ src, name }: { src?: string | null; name: string }) {
  return (
    <Avatar size="sm" aria-hidden>
      {src && <AvatarImage src={src} alt="" />}
      <AvatarFallback className="text-[0.625rem] font-medium">{initials(name)}</AvatarFallback>
    </Avatar>
  );
}

/** The picture of a member: the photo of their contact card, or their initials. */
export function MemberPicture({ userId, name }: { userId: string; name: string }) {
  return <Picture src={useObjectUrl(useMemberPhoto(userId).data)} name={name} />;
}

/** The picture of a contact. */
export function ContactPicture({ contact: c }: { contact: Contact }) {
  return <Picture src={useObjectUrl(useContactPhoto(c.id, c.photo_etag).data)} name={c.name} />;
}

/** A member in a `Select`: their picture, then their name (DESIGN.md → The Face First Rule). */
export function MemberItem({
  userId,
  name,
  ...props
}: { userId: string; name: string } & Omit<ComponentProps<typeof SelectItem>, "value">) {
  return (
    // What the member types looks for the name, not for the initials.
    <SelectItem value={userId} textValue={name} {...props}>
      <MemberPicture userId={userId} name={name} />
      <span className="truncate">{name}</span>
    </SelectItem>
  );
}

/** Someone the field offers. */
export interface Suggestion {
  /** What picking them gives: an email address. */
  value: string;
  name: string;
  picture: ReactNode;
}

/**
 * A field for the address of someone, which offers the people it knows with their picture. The
 * arrow keys go through them and Enter picks one; anything else can be typed as well.
 */
export function PersonInput({
  value,
  people,
  label,
  onChange,
  onPick,
  onEnter,
  onBlur,
  ref,
  ...props
}: {
  value: string;
  /** Those that match what is typed. */
  people: Suggestion[];
  /** The name of the list. */
  label: string;
  onChange: (text: string) => void;
  onPick: (value: string) => void;
  /** Enter, or a comma, with nobody chosen in the list. */
  onEnter: (key: string) => boolean;
} & Omit<ComponentProps<typeof Input>, "value" | "onChange" | "onKeyDown">) {
  const listId = useId();
  const field = useRef<HTMLInputElement>(null);
  const [open, setOpen] = useState(false);
  /** Who the arrow keys are on; nobody until they are used, so that Enter keeps what is typed. */
  const [active, setActive] = useState(-1);
  const shown = open && people.length > 0;
  const current = shown ? people[active] : undefined;
  const optionId = (i: number) => `${listId}-${i}`;

  const move = (to: number) => {
    setOpen(true);
    if (!people.length) return;
    const i = (to + people.length) % people.length;
    setActive(i);
    document.getElementById(optionId(i))?.scrollIntoView({ block: "nearest" });
  };
  const pick = (v: string) => {
    onPick(v);
    setOpen(false);
    setActive(-1);
  };

  return (
    <Popover open={shown} onOpenChange={(o) => !o && setOpen(false)}>
      <PopoverAnchor asChild>
        <Input
          {...props}
          ref={(el) => {
            field.current = el;
            if (typeof ref === "function") ref(el);
            else if (ref) ref.current = el;
          }}
          value={value}
          role="combobox"
          autoComplete="off"
          aria-autocomplete="list"
          aria-haspopup="listbox"
          aria-expanded={shown}
          aria-controls={shown ? listId : undefined}
          aria-activedescendant={current ? optionId(active) : undefined}
          onClick={() => setOpen(true)}
          onChange={(e) => {
            setOpen(true);
            setActive(-1);
            onChange(e.target.value);
          }}
          onBlur={(e) => {
            setOpen(false);
            setActive(-1);
            onBlur?.(e);
          }}
          onKeyDown={(e) => {
            // An input method is composing: its keys are not ours.
            if (e.nativeEvent.isComposing) return;
            if (e.key === "ArrowDown") move(active + 1);
            else if (e.key === "ArrowUp") move(active < 0 ? -1 : active - 1);
            else if (e.key === "Escape" && shown) {
              e.stopPropagation();
              setOpen(false);
            } else if (e.key === "Enter" && current) pick(current.value);
            else if (!onEnter(e.key)) return;
            e.preventDefault();
          }}
        />
      </PopoverAnchor>
      <PopoverContent
        role="presentation"
        align="start"
        className="w-(--radix-popover-trigger-width) min-w-56 gap-0 p-2"
        onOpenAutoFocus={(e) => e.preventDefault()}
        onCloseAutoFocus={(e) => e.preventDefault()}
        onInteractOutside={(e) => {
          if (e.target instanceof Node && field.current?.contains(e.target)) e.preventDefault();
        }}
        // The field handles Escape itself.
        onEscapeKeyDown={(e) => e.preventDefault()}
        onMouseDown={(e) => e.preventDefault()}
        // In a dialog, only what is inside it scrolls: the list is outside, and scrolls all the same.
        onWheel={(e) => e.stopPropagation()}
        onTouchMove={(e) => e.stopPropagation()}
      >
        <div
          id={listId}
          role="listbox"
          aria-label={label}
          className="max-h-[min(16rem,calc(var(--radix-popover-content-available-height)-1rem))] overflow-y-auto"
        >
          {people.map((p, i) => (
            // biome-ignore lint/a11y/useKeyWithClickEvents: the field handles the keys
            <div
              key={p.value}
              id={optionId(i)}
              role="option"
              tabIndex={-1}
              aria-selected={i === active}
              className="flex min-h-(--control-sm) items-center gap-3 rounded-md px-3 py-2 text-sm select-none aria-selected:bg-muted"
              onMouseMove={() => setActive(i)}
              onClick={() => pick(p.value)}
            >
              {p.picture}
              <span className="grid min-w-0">
                <span className="truncate">{p.name}</span>
                <span className="truncate text-xs text-muted-foreground">{p.value}</span>
              </span>
            </div>
          ))}
        </div>
      </PopoverContent>
    </Popover>
  );
}
