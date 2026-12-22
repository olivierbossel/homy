import { z } from "zod";

/** Form schemas shared by every client. Messages are i18n keys. */
export const loginSchema = z.object({
  email: z.email("validation.email"),
  password: z.string().min(1, "validation.required"),
});
export type LoginForm = z.infer<typeof loginSchema>;

export const registerSchema = z.object({
  name: z.string().trim().min(1, "validation.required"),
  email: z.email("validation.email"),
  password: z.string().min(10, "validation.passwordLength"),
  household_name: z.string().trim().optional(),
  invite_code: z.string().trim().optional(),
});
export type RegisterForm = z.infer<typeof registerSchema>;

export const serverSchema = z.object({
  url: z.string().trim().min(3, "validation.required"),
});
