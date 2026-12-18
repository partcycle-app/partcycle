// Single-page app: every screen sits behind the login and talks to the API
// from the browser, so nothing is rendered on a server or at build time.
export const ssr = false;
export const prerender = false;
