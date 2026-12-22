import type { ReactNode } from "react";
import { Logo } from "@/components/logo";

export function AuthLayout({
  title,
  hint,
  children,
}: {
  title: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <div className="grid min-h-dvh place-items-center p-4">
      <div className="panel w-full max-w-md p-8 sm:p-10">
        <Logo className="mb-10" />
        <h1 className="text-3xl font-light tracking-tight">{title}</h1>
        {hint && <p className="mt-2 text-sm text-muted-foreground">{hint}</p>}
        <div className="mt-8">{children}</div>
      </div>
    </div>
  );
}

export function FieldError({ message }: { message?: string }) {
  if (!message) return null;
  return (
    <p role="alert" className="text-sm text-destructive">
      {message}
    </p>
  );
}
