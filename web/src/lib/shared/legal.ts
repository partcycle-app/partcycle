/**
 * Where whoever runs this PartCycle has their terms of service and privacy
 * policy, from `VITE_TERMS_URL` and `VITE_PRIVACY_URL` at build time. Empty: no
 * link, as the texts of the hosted app hold for nobody else.
 */
export const termsUrl = (import.meta.env.VITE_TERMS_URL as string | undefined) ?? '';
export const privacyUrl = (import.meta.env.VITE_PRIVACY_URL as string | undefined) ?? '';
