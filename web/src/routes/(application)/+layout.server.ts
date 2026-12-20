export function load(): { year: number } {
  return { year: new Date().getFullYear() };
}
