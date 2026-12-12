const api: string = import.meta.env.VITE_API_URL;
if (import.meta.env.PROD) {
  const { VITE_SENTRY_DSN } = import.meta.env;
  console.log(VITE_SENTRY_DSN);
}
console.log(import.meta.env.MODE, api);
