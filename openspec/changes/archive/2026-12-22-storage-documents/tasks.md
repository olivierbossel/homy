## 1. Server

- [x] 1.1 `homy-storage` crate (local FS / S3 via object_store)
- [x] 1.2 Migration `0004_documents.sql`: files, folders, documents
- [x] 1.3 `homy-core::documents`: upload, list/search (RRF), get, update, delete, folders, tags, index job
- [x] 1.4 Routes + upload body limit; register `document.index` handler in the worker

## 2. App

- [x] 2.1 Hooks for documents, folders, tags, upload and file download in `packages/core`
- [x] 2.2 Documents page: search, filters, upload/drop, list, detail sheet with preview and editing

## 3. Tests

- [x] 3.1 Upload, dedupe, isolation, download, update, delete (blob GC), folder delete, text search, PDF indexing
