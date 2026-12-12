//! The core the tools of grove share: the files of a Node.js project, where its `require()`s and
//! `import`s point, and how to edit its sources. Nothing here knows about any one tool.

pub mod edit;
pub mod parse;
pub mod resolve;
pub mod source;
pub mod walk;
