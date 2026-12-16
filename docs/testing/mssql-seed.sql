CREATE DATABASE acme_shop;
GO
USE acme_shop;
GO
CREATE TABLE dbo.customers (id int IDENTITY(1,1) PRIMARY KEY, name nvarchar(100) NOT NULL, email varchar(190) NULL);
CREATE TABLE dbo.invoices (id bigint IDENTITY(1,1) PRIMARY KEY, number nvarchar(20) NOT NULL, customer_id int NULL REFERENCES dbo.customers(id), status varchar(10) NOT NULL DEFAULT 'open', amount decimal(10,2) NOT NULL, due_at date NULL, paid bit NOT NULL DEFAULT 0, meta nvarchar(max) NULL, created_at datetime2(3) NOT NULL DEFAULT SYSUTCDATETIME(), ref uniqueidentifier NOT NULL DEFAULT NEWID());
CREATE INDEX invoices_status_index ON dbo.invoices(status);
GO
EXEC('CREATE SCHEMA sales');
GO
CREATE TABLE sales.orders (id int PRIMARY KEY, total float NULL);
CREATE TABLE dbo.logs (line nvarchar(200));
GO
CREATE VIEW dbo.open_invoices AS SELECT id, number, amount FROM dbo.invoices WHERE status = 'open';
GO
INSERT INTO dbo.customers (name, email) VALUES (N'Ana', 'ana@example.com'), (N'Budi', NULL), (N'Citra', 'citra@example.com');
DECLARE @i int = 1;
WHILE @i <= 250 BEGIN
  INSERT INTO dbo.invoices (number, customer_id, status, amount, due_at, paid, meta) VALUES (CONCAT('INV-', RIGHT('0000' + CAST(@i AS varchar(10)), 4)), (@i % 3) + 1, CASE @i % 3 WHEN 0 THEN 'open' WHEN 1 THEN 'paid' ELSE 'void' END, @i * 12.5, DATEADD(day, @i, '2026-01-01'), @i % 2, CASE WHEN @i % 4 = 0 THEN N'{"source":"web"}' END);
  SET @i += 1;
END;
INSERT INTO sales.orders VALUES (1, 10.5), (2, NULL);
GO
