# Spec Delta

## REMOVED Requirements

### Requirement: A file of keywords
**Reason**: The configuration file of the capability `configuration-file` takes its place. It saves and loads keywords together with the categories, groups and accounts they belong to, and creates those that the app does not have.
**Migration**: **Save keywords** and **Load keywords** become **Save configuration** and **Load configuration**. A file of keywords saved before loads as a configuration file. Unlike before, loading leaves the keywords of categories and accounts that the file does not name as they are; to remove those keywords, name the category or account with an empty Keywords cell.
