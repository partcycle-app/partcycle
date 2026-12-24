/** Where the API runs; tests call it directly to set up data. */
export const apiUrl = 'http://localhost:8080';
/** Where `vite preview` serves the web build. */
export const webUrl = 'http://localhost:4173';
/** Stands in for Intervals.icu (fake-intervals.ts). */
export const intervalsUrl = 'http://localhost:4180';
/** Mailpit's HTTP API, which holds every email the API sent. */
export const mailpitUrl = process.env.MAILPIT_URL ?? 'http://localhost:8025';
