## ADDED Requirements

### Requirement: Import existing folders
The system SHALL let a household owner import a folder of a connected storage into Photos or
Documents, in the Family space or a member's space, without copying its files. Each supported file
SHALL become a photo or a document processed by the usual pipelines. Hidden files, NAS system
folders and the storage's own Homy folder SHALL be skipped. Only owners SHALL manage imports.

#### Scenario: Import a photo library
- **WHEN** the owner imports `photo` from a storage holding `photo/2019/lake.png` and `photo/2019/notes.txt`
- **THEN** lake.png appears in Photos with a thumbnail, the text file is skipped, and the file stays
  at `photo/2019/lake.png` on the storage with nothing copied under the Homy folder

#### Scenario: Documents keep their folders
- **WHEN** the owner imports `scans` holding `scans/Taxes/2025 return.txt` into a member's space
- **THEN** the member has the document "2025 return" in the folder `scans/Taxes`, and the owner
  doesn't see it

#### Scenario: Homy's own folder
- **WHEN** the owner tries to import `Homy/Photos`
- **THEN** the API answers 400

#### Scenario: Members
- **WHEN** a member who isn't the owner tries to import a folder
- **THEN** the API answers 403

### Requirement: Rescans
The system SHALL scan imported folders every hour and on demand. New files SHALL be added, files
whose size or modification time changed SHALL be processed again, and files gone from the storage
SHALL leave Homy, except when a folder that had files lists empty, which SHALL leave its items as
they are.

#### Scenario: A new photo on the NAS
- **WHEN** a photo is added to an imported folder and the owner clicks "Scan now"
- **THEN** it appears in Photos

#### Scenario: Unmounted share
- **WHEN** an imported folder lists empty after having files
- **THEN** its items stay and the import says the folder looks empty

### Requirement: Imported files belong to the household
The system SHALL never move, rename or encrypt imported files. Deleting an imported item in Homy
SHALL hide it for good and keep the file, unless the import is set to delete files on the storage,
in which case the file SHALL be deleted. Removing an import SHALL take its items out of Homy and
keep the files. A storage with imports SHALL NOT be removable.

#### Scenario: Delete in Homy
- **WHEN** a member deletes an imported photo and the folder is scanned again
- **THEN** the file is still on the storage and the photo doesn't come back

#### Scenario: Delete files too
- **WHEN** the import is set to delete files on the storage and a member deletes an imported document
- **THEN** the file is deleted on the storage

#### Scenario: Remove an import
- **WHEN** the owner removes an import
- **THEN** its photos or documents leave Homy, the files stay, and the storage can then be removed
