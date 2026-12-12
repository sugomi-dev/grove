import createMDX from "@next/mdx";

const withMDX = createMDX({
  options: {
    remarkPlugins: [["remark-gfm", { singleTilde: false }]],
    providerImportSource: "@mdx-js/react",
  },
});

export default withMDX({ pageExtensions: ["ts", "tsx", "mdx"] });
