import { OGImageRoute } from "astro-og-canvas";

export const { getStaticPaths, GET } = OGImageRoute({ param: "slug", pages: {}, getImageOptions: () => ({}) });
