// Calendar: the family's week (school, sport, appointments), past and coming events.
import type { Seed } from "../context.ts";
import type { Row } from "../lib/api.ts";
import { at, next } from "../lib/dates.ts";

export default async function calendar(seed: Seed) {
  const { gisele, olivier, sebastien, fanny } = seed.users;
  const sport = await sebastien.api.post<Row>("/api/calendars", {
    name: "Foot",
    color: "green",
    space: "mine",
  });
  const work = await olivier.api.post<Row>("/api/calendars", {
    name: "Travail",
    color: "amber",
    space: "mine",
  });

  const family = (e: Record<string, unknown>) =>
    gisele.api.post("/api/events", { tz: "Europe/Zurich", space: "family", ...e });
  const wed = next(3);
  const sat = next(6);
  const sun = next(0);

  // Every week.
  await family({
    title: "Cours de piano de Fanny",
    starts_at: at(wed - 7, "16:00"),
    ends_at: at(wed - 7, "17:00"),
    rrule: "FREQ=WEEKLY;BYDAY=WE",
    location: "Conservatoire de Lausanne, Rue de la Grotte 2",
    reminders: [30],
  });
  await family({
    title: "Poubelles et papier",
    starts_at: at(next(1) - 7, "00:00"),
    all_day: true,
    rrule: "FREQ=WEEKLY;BYDAY=MO",
  });
  await family({
    title: "Courses de la semaine",
    starts_at: at(sat - 7, "09:30"),
    ends_at: at(sat - 7, "10:30"),
    rrule: "FREQ=WEEKLY;BYDAY=SA",
    location: "Migros Pully",
  });

  // Coming up.
  await family({
    title: "Contrôle dentaire Gisèle",
    starts_at: at(6, "14:30"),
    ends_at: at(6, "15:15"),
    location: "Cabinet dentaire Dr Muller, Avenue de Lavaux 82, Pully",
    reminders: [60, 1440],
  });
  await family({
    title: "Anniversaire de Léa",
    starts_at: at(sat, "14:00"),
    ends_at: at(sat, "18:00"),
    location: "Chez les Dubois, Chemin du Pré 3, Pully",
    notes: "Apporter un cadeau (budget CHF 25.-)",
  });
  await family({
    title: "Dîner chez Mamie et Papi",
    starts_at: at(sun, "12:00"),
    ends_at: at(sun, "15:00"),
    location: "Avenue C.-F. Ramuz 41, Lutry",
    guests: [{ name: "Jacqueline Bossel", email: "jacqueline.bossel@bluewin.ch" }],
  });
  // In Olivier's Inbox until they answer.
  await gisele.api.post("/api/events", {
    tz: "Europe/Zurich",
    space: "mine",
    title: "Apéro avec les voisins",
    starts_at: at(4, "18:30"),
    ends_at: at(4, "20:30"),
    location: "Chemin du Pré 7, Pully",
    guests: [{ name: "Olivier", email: "olivier.bossel@gmail.com" }],
  });
  await family({
    title: "Camp de ski de Fanny",
    starts_at: at(40, "00:00"),
    ends_at: at(45, "00:00"),
    all_day: true,
    location: "Les Diablerets",
  });
  await family({
    title: "Réunion de parents",
    starts_at: at(13, "19:30"),
    ends_at: at(13, "21:00"),
    location: "Collège Arnold Reymond, Pully",
  });
  await family({
    title: "Vacances d'été en Sardaigne",
    starts_at: at(190, "00:00"),
    ends_at: at(204, "00:00"),
    all_day: true,
  });

  // Past.
  await family({
    title: "Service de la voiture",
    starts_at: at(-9, "08:00"),
    ends_at: at(-9, "09:00"),
    location: "Garage du Lac, Lutry",
  });
  await family({
    title: "Spectacle de l'école",
    starts_at: at(-16, "18:30"),
    ends_at: at(-16, "20:00"),
  });

  // Private calendars.
  await sebastien.api.post("/api/events", {
    calendar_id: sport.id,
    title: "Entraînement FC Pully",
    starts_at: at(next(2) - 7, "19:00"),
    ends_at: at(next(2) - 7, "20:30"),
    rrule: "FREQ=WEEKLY;BYDAY=TU,TH",
    location: "Stade de Rosiaz",
    tz: "Europe/Zurich",
  });
  await sebastien.api.post("/api/events", {
    calendar_id: sport.id,
    title: "Match FC Pully – Stade Lausanne",
    starts_at: at(sat + 7, "15:00"),
    ends_at: at(sat + 7, "17:00"),
    location: "Stade de Rosiaz",
    tz: "Europe/Zurich",
  });
  await olivier.api.post("/api/events", {
    calendar_id: work.id,
    title: "Sprint review",
    starts_at: at(next(5) - 7, "10:00"),
    ends_at: at(next(5) - 7, "11:00"),
    rrule: "FREQ=WEEKLY;INTERVAL=2;BYDAY=FR",
    meeting_url: "https://meet.example.com/sprint-review",
    tz: "Europe/Zurich",
  });
  await olivier.api.post("/api/events", {
    calendar_id: work.id,
    title: "Lunch avec Julien",
    starts_at: at(2, "12:15"),
    ends_at: at(2, "13:30"),
    location: "Café de Grancy, Lausanne",
    tz: "Europe/Zurich",
  });
  await fanny.api.post("/api/events", {
    title: "Rendre le livre à la bibliothèque",
    starts_at: at(3, "00:00"),
    all_day: true,
    space: "mine",
    tz: "Europe/Zurich",
  });
  // The football parents see the matches and add theirs, without an account.
  await sebastien.api.post("/api/calendar-shares", {
    calendar_ids: [sport.id],
    allow_edit: true,
  });
  seed.log("Family calendar with weekly events, private Foot (shared by link) and Travail");
}
