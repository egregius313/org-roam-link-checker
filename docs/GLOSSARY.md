# Link Checking

Vocabulary for checking links between Org-roam notes and their targets.
For behavior and implementation choices, see [usage](usage.md) and
[design decisions](design.md).

## Language

**Source file**:
The note containing a link.

**Destination**:
The path or **Node ID** named by a link, before resolving it to a target.

**File link**:
A link whose **Destination** names a filesystem target.

**Node ID**:
An identifier for a note or heading, independent of its file path.

**ID link**:
A link whose **Destination** is a **Node ID**.

**External ID**:
A **Node ID** defined in an allowed note collection outside the checked
Org-roam database.

**Broken file link**:
A **File link** whose target is unavailable or disallowed by the checking policy.

**Unknown ID**:
A **Node ID** referenced by an **ID link** that is neither present in the checked
database nor accepted as an **External ID**.

**Failed link**:
A **Broken file link** or an **ID link** with an **Unknown ID**.
_Avoid_: Broken file link as an umbrella term for both kinds of failure.

**Ignored path**:
A **File link** destination explicitly excluded from checking.

**Suggested fix**:
A possible cause or repair for a **Failed link**, offered for review rather
than applied automatically.
_Avoid_: Automatic repair.
