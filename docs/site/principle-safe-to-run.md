---
title: "Safe to run"
description: "A file is replaced only when its new content is complete. What graphfmt does when something goes wrong."
permalink: /principles/safe-to-run/
nav_order: 16
grapharch:
  subject: urn:graphfmt:website:page:principle-safe-to-run
---

# Safe to run

A file is replaced only when its new content is complete.

## What it means

Here a quote is missing. graphfmt says where, and does not touch the file:

```text
broken.ttl:2:17: error: expected character within IRI or short string
```

For every file, graphfmt:

1. writes the new content to a temporary file in the same directory;
2. makes sure that it is on disk, with the permissions of the old file;
3. checks that no other program changed the old file in the meantime;
4. puts the new file in the place of the old one, in one step.

If something fails before the last step, your file is as it was. The other files on the
command line are still formatted.

A file that is formatted already is not written at all. Its modification time stays the
same, so build tools do not start work for nothing.

## Why

A formatter writes over your own files, often from a hook that you do not see. A full
disk, a crash or an invalid file should never cost you your work.

## See it first

`graphfmt --check *.ttl` writes nothing. It lists the files that would change. See
[Usage](usage.md#check-files-without-changing-them).
