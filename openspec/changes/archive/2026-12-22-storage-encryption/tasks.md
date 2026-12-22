## 1. Server
- [x] 1.1 Migration `0026_storage_encryption.sql` (identities, flags, `files.identity_id`)
- [x] 1.2 `storage::crypt`: create, seal, encrypt, decrypt, wanted key
- [x] 1.3 Placement re-encrypts or decrypts when the wanted key changes; `.age` names
- [x] 1.4 Private uploads encrypted before the first write
- [x] 1.5 `encrypted` on storages, `PUT /storage/private-encryption`, `POST /storage/keys/export`
- [x] 1.6 Integration tests (encrypted storage, toggles, private spaces, exported key decrypts)

## 2. App
- [x] 2.1 Encrypt switch in the storage dialog, Encrypted badge, export-key dialog
- [x] 2.2 Private spaces section; EN/FR strings

## 3. Tests and docs
- [x] 3.1 E2E: encrypted storage, `.age` file on disk, photo still shown, key export, private switch
- [x] 3.2 Self-hosting docs
