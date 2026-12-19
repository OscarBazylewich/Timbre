//! The project's rules as tests (tests\workspace.rs), with no code of their own here: no JavaScript engine in the
//! build and none of squig.link's code anywhere (the app's own version replaced it), every file written through
//! base::files, every web address fetched through net, registry writes, shell opens and program starts only in
//! winsys, no remote content in the page, and the text rules of the project's files. Each rule is also shown to
//! catch a planted case, so none can pass by finding nothing.
