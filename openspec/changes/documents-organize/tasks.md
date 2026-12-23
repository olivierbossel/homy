## 1. Server
- [x] 1.1 Migration `0040_documents_organize`: `folder_set_by_member`, `tags_set_by_member`, `auto_filed`, folder name index
- [x] 1.2 `documents::settings`: household settings (filing preset, rules, folder language, creating folders, tags, duplicates, scan mode) and member preferences (chat filing, scan mode, page outline, sort, folder tree)
- [x] 1.3 `documents::filing`: Standard preset in EN/FR, templates, finding or creating folders in the document's space, `{person}` from the reader or the uploader
- [x] 1.4 Reader: members' names and folder paths as hints; `people` and `folder` in the extraction; six new kinds
- [x] 1.5 Index: automatic tags (issuer, year, AI) up to the limit, unless a member set tags; filing after reading
- [x] 1.6 Upload: `duplicate_of`; member choices recorded on upload, edit and move
- [x] 1.7 Inbox and scans follow the member's preferences (review, page outline, scan mode)
- [x] 1.8 Routes: settings (admins write), preferences, unfile, organize, list `sort`; OpenAPI

## 2. App
- [x] 2.1 Hooks and strings (EN/FR): settings, preferences, unfile, organize, move, folder paths, new kinds
- [x] 2.2 Settings sheet (Me / Household), also linked from Settings → Apps; shared settings fields
- [x] 2.3 Folder tree (sheet on phones), drag documents onto folders, context menus on documents and folders
- [x] 2.4 Sheet: "Filed in … · Undo"; folder picker by path; duplicate toast on upload

## 3. Tests
- [x] 3.1 Unit tests: rules, templates, `{person}`, settings defaults and checks; `folderPath` (client)
- [x] 3.2 Integration tests (`documents_organize.rs`): filing by kind and Undo, member folders kept, AI issuer and person, settings by admins only, rules and presets, organize, private folders, duplicates, member preferences in scans and the Inbox
- [x] 3.3 e2e (`documents-organize.spec.ts`): filed by type, Undo, move by menu and by drag, duplicate warning; household settings vs member, member preferences; folder sheet on a phone
