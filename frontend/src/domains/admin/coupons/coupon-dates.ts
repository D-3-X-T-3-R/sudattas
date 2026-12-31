/** <input type="datetime-local"> gives "YYYY-MM-DDTHH:mm" in local time, no offset. */
export function toRfc3339FromLocalInput(value: string): string {
  const d = new Date(value);
  if (!value.trim() || !Number.isFinite(d.getTime())) throw new Error("Enter a valid start and end date.");
  return d.toISOString();
}

/** The other way round, for filling a datetime-local input. */
export function toLocalInput(date: Date): string {
  return new Date(date.getTime() - date.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
}
