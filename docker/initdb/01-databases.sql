-- Iris-Bot standalone databases. Each service owns its own database so that
-- migrations never collide, even though they share one Postgres instance.
CREATE DATABASE iris_engine OWNER iris;
CREATE DATABASE iris_gateway OWNER iris;
CREATE DATABASE iris_llm OWNER iris;
