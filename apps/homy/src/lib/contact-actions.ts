import { Mail, Phone } from "lucide-react";
import type { ItemAction } from "@/components/item-menu";

type T = (key: string) => string;

/** Call a number with the device's phone. */
export const callAction = (t: T, phone: string): ItemAction => ({
  label: t("contacts.call"),
  icon: Phone,
  onSelect: () => window.open(`tel:${phone.replace(/[^\d+*#]/g, "")}`, "_self"),
});

/** Write to an address with the device's mail app. */
export const mailAction = (t: T, email: string): ItemAction => ({
  label: t("contacts.email"),
  icon: Mail,
  onSelect: () => window.open(`mailto:${email}`, "_self"),
});
