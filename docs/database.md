---
title: Database contracts
weight: 5
---

## Stored rows

`tags` contains an integer `id`, JSON `name` and `slug`, nullable `type`, nullable integer `order_column`, and nullable `created_at` / `updated_at`. `taggables` contains `tag_id`, `taggable_id`, and `taggable_type`. Its unique key covers all three columns.

Reading a tag does not rewrite its slug, translations, order or timestamps. Historical slugs remain valid until a name update regenerates the slug map. Existing IDs and morph aliases are used directly. Imports can retain null order values and timestamps. The schema helper only creates new tables; it performs no automatic migration or normalization.

New names must be a nonempty JSON object with nonblank string values. Locale keys accept ASCII letters, digits, hyphens and underscores so they cannot inject JSON path operators. Unicode names remain in JSON; new slugs transliterate to lowercase ASCII and replace separators with hyphens. Imported slugs are never recalculated on reads. Decide whether to preserve redirects before renaming existing tags.

## Transactions and errors

Run database operations within a real framework request, command, or `Application::scope`. Operations follow the selected tag model's native connection metadata, or the scoped default when it has no named connection. Owners, tags and assignments must share that connection. Cross-database tag relations are not supported. The application owns connection configuration.

Assignment writes validate IDs and run in transactions. A failed name sync rolls back newly created tags as well as pivots. A scoped sync cannot detach another namespace or another morph type. Callers may wrap several operations in `db::transaction`; nested operations join the transaction through framework savepoints.

Functions return `laravel::Result`. Invalid package input is represented by `spatie_tags::Error` inside the framework error; database and translatable errors retain their own types. Invalid writes do not silently succeed. The package does not swallow database failures.

The existing JSON schema has no uniqueness constraint for arbitrary locale names or slugs. `find_or_create` deduplicates sequential calls, not concurrent requests. Applications that require strict uniqueness must serialize tag creation, for example through a single tagging job. Distinct names may generate the same slug. Imported duplicate matches use display order then ID; review collisions before enabling a new locale.

Concurrent sync operations on the same owner should be serialized by the application. The transaction guarantees rollback of a failed operation; it does not promise last-writer-wins semantics across concurrent syncs. Polymorphic owner existence is the caller's responsibility.

## Topic queries

The tables remain ordinary framework database tables. Build topic counts by joining `taggables` to your posts table, restricting `taggable_type`, published status and archived flags. Related-topic joins must restrict both pivot aliases to the same morph type. The package deliberately does not embed blog-specific publication rules in `Tag`.

SQLite behavior is covered by the real database integration suite, including reopening a file database. Driver features enable MySQL and PostgreSQL; runtime checks on those engines are tracked separately in [testing](testing.md). SQLite LIKE is not a Unicode case-folding engine. Exact-name case sensitivity follows the database collation; use canonical names in callers when cross-engine consistency matters.
