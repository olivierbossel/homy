-- Todo: a low, medium or high priority instead of the Important flag.
ALTER TABLE todo_tasks ADD COLUMN priority SMALLINT CHECK (priority BETWEEN 1 AND 3);
UPDATE todo_tasks SET priority = 3 WHERE important;
ALTER TABLE todo_tasks DROP COLUMN important;
