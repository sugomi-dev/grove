exports.createPages = async ({ actions }) => {
  actions.createPage({ path: "/post", component: `${__dirname}/src/templates/post.js` });
};
